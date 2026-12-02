# Arquitectura Técnica — Phantom OS

Este documento describe la arquitectura interna, el modelo de concurrencia, los mecanismos Win32/NT, el sistema de licenciamiento y el flujo de compilación de **Phantom OS v2.0.3** (`x86_64-pc-windows-msvc`).

---

## 1. Arquitectura del Workspace Rust

El proyecto se organiza como un Cargo Workspace de tres crates para mantener una separación estricta entre la capa Win32/lógica y la interfaz gráfica:

```mermaid
graph TD
    subgraph Workspace["Phantom OS (Cargo Workspace)"]
        APP["phantom-app<br/>(GUI eframe/egui + System Tray + UAC Manifest)"]
        KEYGEN["phantom-keygen<br/>(CLI / Interactivo Generador de Licencias)"]
        CORE["phantom-core<br/>(Lógica Win32/NT sin dependencias de GUI)"]
    end

    APP --> CORE
    KEYGEN --> CORE

    subgraph CoreModules["Módulos de phantom-core"]
        WINAPI["winapi.rs<br/>NT API RAII, procesos, íconos, stealth, mutex"]
        ZOOM["zoom.rs<br/>Escáner float y hilo Zoom Lock (50ms)"]
        INPUT["input.rs<br/>SendInput con scan codes + guard de primer plano"]
        MACROS["macros.rs<br/>Hook WH_KEYBOARD_LL + Spammer + Combo L-CTRL"]
        AUTH["auth.rs<br/>HWID nativo + HMAC-SHA256 + Lic.dat"]
        CFG["config.rs<br/>Constantes, presets y PhantomOS_Config.ini"]
    end

    CORE --> WINAPI
    CORE --> ZOOM
    CORE --> INPUT
    CORE --> MACROS
    CORE --> AUTH
    CORE --> CFG
```

### Detalle de Crates

1. **`crates/phantom-core`**: Biblioteca pura Windows (`windows` v0.58) sin dependencias de GUI.
   - `winapi.rs`: Resolución dinámica de punteros de `ntdll.dll` (`NtOpenProcess`, `NtReadVirtualMemory`, `NtWriteVirtualMemory`, `NtProtectVirtualMemory`, `NtClose`), wrapper RAII `ProcessHandle`, enumeración de procesos y módulos (`CreateToolhelp32Snapshot`), extracción de íconos (`WM_GETICON`, `GCLP_HICON`, `ExtractIconExW` + conversión `HICON` → RGBA), `SetWindowDisplayAffinity` y control de instancia única (`CreateMutexW`).
   - `zoom.rs`: Escáner por bloques (`1 MB`) de valores `f32` (`39.0`, `35.0` y valores recientes), filtrado por dirección, escritura protegida y bucle continuo de mantenimiento (`KEEP_ALIVE_INTERVAL_MS = 50`).
   - `input.rs`: Mapeo de nombres de teclas a `VIRTUAL_KEY`, conversión a scan codes (`MapVirtualKeyW`), inyección hardware vía `SendInput`, rastreo de teclas presionadas para liberación segura (`release_all_keys`) y verificación obligatoria con `GetForegroundWindow`.
   - `macros.rs`: Motor de Auto-Potas y Combo Rotativo con sincronización mediante `AtomicBool` + `Condvar`, debounce de `300ms` para hotkeys y hook global de teclado `WH_KEYBOARD_LL` ejecutado en su propio hilo de mensajes Win32.
   - `auth.rs`: Generación de HWID estable de 16 caracteres hexadecimales a partir de `HKLM\SOFTWARE\Microsoft\Cryptography\MachineGuid` y el número de serie del volumen `C:\`, más verificación `HMAC-SHA256` (RFC 2104) y lectura/escritura en `%APPDATA%\PhantomOS_Lic.dat`.
   - `config.rs`: Constantes globales (`ZOOM_MIN = 39.0`, `ZOOM_MAX = 130.0`, presets de camuflaje y combos) y serialización/carga segura de `%APPDATA%\PhantomOS_Config.ini`.

2. **`crates/phantom-app`**: Aplicación de escritorio Windows (`windows_subsystem = "windows"` en release).
   - `main.rs`: Adquisición de instancia única y configuración del viewport `eframe`.
   - `state.rs`: Estado central (`Login` → `Selector` → `Dashboard`), coordinación de motores, consumo del canal de logs y sincronización de estado con el System Tray.
   - `ui_login.rs`, `ui_selector.rs`, `ui_dashboard.rs`, `theme.rs`: Pantallas y paleta visual oscura (`egui`).
   - `tray.rs`: Controlador de bandeja del sistema (`tray-icon`), ocultamiento al cerrar/minimizar, restauración por clic/doble clic y actualización dinámica de ícono, tooltip y menú cuando el camuflaje está activo.
   - `build.rs`: Embebe `assets/icon.ico` y, en compilaciones `release` (o con `PHANTOM_FORCE_UAC=1`), el manifiesto `assets/app.manifest` (`requireAdministrator`).

3. **`crates/phantom-keygen`**: Herramienta administrativa independiente que reutiliza `phantom_core::auth::generate_license_for_hwid` para emitir llaves en modo interactivo o por argumento CLI.

---

## 2. Modelo de Concurrencia y Flujo de Datos

Para garantizar respuesta instantánea de la interfaz y estabilidad frente a desconexiones del juego:

```mermaid
flowchart LR
    UI["Hilo UI (eframe/egui)"]
    SCAN["Hilo Escáner de Procesos<br/>(cada 2s en Selector)"]
    ZOOM_T["Hilo Zoom Lock<br/>(cada 50ms)"]
    HOOK_T["Hilo Hook Global<br/>(WH_KEYBOARD_LL + GetMessageW)"]
    SPAM_T["Hilo Auto-Potas<br/>(Condvar wait)"]
    COMBO_T["Hilo Combo Rotativo<br/>(Condvar + polling L-CTRL)"]
    TRAY_T["Hilos Tray<br/>(MenuEvent & TrayIconEvent)"]
    BUS(("crossbeam-channel<br/>LogEvent"))

    ZOOM_T --> BUS
    HOOK_T --> SPAM_T
    SPAM_T --> BUS
    COMBO_T --> BUS
    BUS --> UI
    SCAN -.-> UI
    TRAY_T -.-> UI
```

- **Canal de Logs (`crossbeam-channel`)**: Todos los motores envían `LogEvent { message, level }` sin bloquear sus hilos críticos; la UI drena los eventos en cada frame y mantiene un buffer circular (`MAX_LOG_ENTRIES = 50`).
- **Cierre Seguro (`Drop`)**: Al salir desde la bandeja del sistema (**clic derecho → Salir**), se detienen los hilos de Zoom y Macros, se desregistra `WH_KEYBOARD_LL` enviando `WM_QUIT`, se sueltan todas las teclas retenidas (`release_all_keys`), se restaura el ícono/título original si hubo camuflaje y `ProcessHandle` libera el handle NT vía `NtClose`.

---

## 3. Detalles de Motores Críticos

### 3.1 Motor de Zoom (`crates/phantom-core/src/zoom.rs`)
1. **Apertura Stealth:** Obtiene un handle del proceso objetivo (`main.exe`) usando `NtOpenProcess` con los permisos mínimos necesarios (`PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION | PROCESS_QUERY_INFORMATION`).
2. **Escaneo de Memoria:** Lee el módulo principal en bloques contiguos de `1 MB` vía `NtReadVirtualMemory`, buscando las representaciones IEEE-754 little-endian de `39.0f32`, `35.0f32` y valores recientes aplicados.
3. **Escritura Protegida y Read-Before-Write:**
   - En cada ciclo de `50ms` del `Zoom Lock`, verifica primero que el proceso siga vivo (`GetExitCodeProcess == STILL_ACTIVE`).
   - Lee cada dirección registrada antes de escribir; solo invoca `NtWriteVirtualMemory` (ajustando temporalmente protección con `NtProtectVirtualMemory` si la página no es escribible) cuando detecta que el cliente revirtió la cámara (por ejemplo tras un warp o muerte).
   - Direcciones con fallos repetidos se descartan automáticamente para evitar lecturas inválidas.

### 3.2 Motor de Entrada y Macros (`input.rs`, `macros.rs`)
- **Simulación por Hardware:** Usa `SendInput` con `KEYEVENTF_SCANCODE` (y `KEYEVENTF_EXTENDEDKEY` cuando corresponde), evitando `PostMessage`/`SendMessage`.
- **Protección de Primer Plano (`GetForegroundWindow`):** Antes de despachar cualquier tecla, valida que el `HWND` activo del sistema coincida con el cliente inyectado, impidiendo fuga de teclas (*input bleeding*) hacia otras ventanas.
- **Auto-Potas (Spammer):** Un hook `WH_KEYBOARD_LL` detecta la tecla configurada (por defecto `F4`) con un debounce de `300ms` y despierta al hilo worker mediante `Condvar`.
- **Combo Rotativo:** Cuando el usuario arma el combo y mantiene presionada la tecla `L-CTRL` (`GetAsyncKeyState(VK_LCONTROL)`), ejecuta la secuencia `(key, delay_secs)` paso a paso. Si se configura una `cancel_key` y esta se presiona, el combo se desarma automáticamente.

### 3.3 Stealth, Camuflaje e Instancia Única (`winapi.rs`, `tray.rs`)
- **Anti-Capturas:** `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` activado por defecto al iniciar la ventana, ocultándola de OBS, Discord y capturas de pantalla estándar.
- **Suplantación Visual:** Permite elegir un preset conocido o cualquier aplicación abierta marcada como `[LIVE]`. Clona el `HICON` real desde la ventana en vivo o desde el `.exe` en disco (`ExtractIconExW`), reemplaza `WM_SETICON` (`ICON_BIG` / `ICON_SMALL`) y el título de la ventana (`SetWindowTextW`), y sincroniza simultáneamente el ícono, tooltip y menú de la bandeja del sistema.
- **Instancia Única:** `acquire_single_instance()` crea un Mutex nombrado Win32 (`CreateMutexW`); si la app ya se encuentra abierta (incluso oculta en bandeja), localiza su ventana y la restaura al primer plano antes de salir.

---

## 4. Sistema de Licenciamiento (HWID + HMAC-SHA256)

```mermaid
sequenceDiagram
    participant U as Usuario
    participant App as Phantom OS
    participant Admin as Administrador (phantom-keygen)

    App->>App: Calcula HWID (MachineGuid + Serial C:\ -> SHA-256 16 hex)
    App->>App: Busca %APPDATA%\PhantomOS_Lic.dat
    alt Sin licencia válida
        App-->>U: Muestra pantalla de bloqueo + HWID
        U->>Admin: Envía HWID (16 hex)
        Admin->>Admin: HMAC-SHA256(secret, HWID) -> XXXX-XXXX-XXXX-XXXX
        Admin-->>U: Entrega Llave de Activación
        U->>App: Ingresa Llave y pulsa ACTIVAR
        App->>App: Verifica HMAC y guarda en %APPDATA%\PhantomOS_Lic.dat
    end
    App-->>U: Abre Selector de Procesos
```

---

## 5. Archivos Persistidos en Tiempo de Ejecución

| Ruta | Propósito |
| :--- | :--- |
| `%APPDATA%\PhantomOS_Lic.dat` | Almacena la llave de activación validada para el HWID actual |
| `%APPDATA%\PhantomOS_Config.ini` | Persiste último Zoom, teclas/delay/hotkey de Auto-Potas y combos editados |
| `phantom_zoom.log` *(opcional)* | Registro de eventos en disco; **desactivado por defecto** y habilitable desde la pestaña `LOGS & DEBUG` |

---

## 6. Compilación y Verificación

- **Pruebas unitarias:**
  ```powershell
  cargo test --offline
  ```
  Ejecuta las 12 pruebas unitarias (`10` en `phantom-core` y `2` en `phantom-app`).
- **Desarrollo (sin UAC):**
  ```powershell
  cargo run -p phantom-app
  ```
  *(Para probar elevación UAC en debug, define `PHANTOM_FORCE_UAC=1` antes de compilar.)*
- **Release distribuible (LTO + strip + UAC embebido):**
  ```powershell
  .\build_release.bat
  ```
  Genera `dist\Phantom OS v2.0.3.exe` y `dist\phantom-keygen.exe`.

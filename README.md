# Phantom OS

> [!WARNING]
> **Proyecto abandonado / Sin mantenimiento (2026-12-02):** Este proyecto ha sido descontinuado de forma definitiva y no recibirá nuevas actualizaciones, correcciones ni soporte. El código fuente y el release final (`v2.0.3`) permanecen publicados tal cual como archivo histórico bajo la [Licencia MIT](LICENSE).

**Phantom OS v2.0.3** es una suite nativa de utilidades para MU Online escrita íntegramente en **Rust** (`x86_64-pc-windows-msvc`), enfocada en **rendimiento, estabilidad y sigilo (Stealth)**. Compila en un único binario independiente de ~4 MB sin dependencias ni runtimes externos, combinando acceso directo a memoria vía NT Native API, simulación de entrada por hardware (`SendInput`) y camuflaje integral de ventana y bandeja del sistema.

---

## 📚 Documentación

| Documento | Descripción |
| :--- | :--- |
| [**GUIDE.md**](GUIDE.md) | Manual completo de usuario final, emisión de licencias para administradores, distribución y solución de problemas. |
| [**ARCHITECTURE.md**](ARCHITECTURE.md) | Documentación técnica del Cargo Workspace, concurrencia, NT Native API, macros, stealth y licenciamiento. |
| [**CHANGELOG.md**](CHANGELOG.md) | Historial de versiones y cambios del proyecto. |
| [**LICENSE**](LICENSE) | Licencia MIT del proyecto. |

---

## ✨ Características Principales

- **👁️ Motor de Zoom con Bloqueo Continuo (`Zoom Lock`):**
  - Acceso a memoria mediante NT Native API (`NtOpenProcess`, `NtReadVirtualMemory`, `NtWriteVirtualMemory`, `NtProtectVirtualMemory`) con manejo RAII de handles (`NtClose`).
  - Escaneo de floats base (`39.0` / `35.0` y valores recientes), rango configurable de `39.0` a `130.0` y bucle `Zoom Lock` cada `50ms` con verificación de proceso vivo y escritura *Read-Before-Write* tras warps o muertes.
- **🧪 Auto-Potas a Nivel de Hardware:**
  - Inyección de teclado vía `SendInput` con scan codes y validación estricta de ventana en primer plano (`GetForegroundWindow`) para evitar *input bleeding*.
  - Activación/desactivación mediante hook global `WH_KEYBOARD_LL` (por defecto `F4`) con debounce de `300ms`.
- **⚔️ Combos Rotativos Dinámicos:**
  - Perfiles preconfigurados y editables (`COMBO BK/SL (1.7s CD)`, `COMBO ELFA (Sin CD)`, `COMBO MAGO (Cancel en [4])`) con retraso por habilidad y `Cancel Key`.
  - Disparo táctico únicamente mientras se mantiene presionada la tecla `L-CTRL`.
- **👻 Modo Stealth y Camuflaje Integral:**
  - Protección anti-capturas (`SetWindowDisplayAffinity` con `WDA_EXCLUDEFROMCAPTURE`) activada al iniciar para ocultar la ventana ante OBS, Discord y capturas de pantalla.
  - Suplantación de título e ícono en ventana, barra de tareas y bandeja del sistema clonando aplicaciones abiertas `[LIVE]` o presets del sistema.
- **🔐 Licenciamiento por Hardware (HWID + HMAC-SHA256):**
  - Generación nativa de HWID (`MachineGuid` en Registro + serial de volumen `C:\` → SHA-256), verificación RFC 2104 `HMAC-SHA256` y almacenamiento en `%APPDATA%\PhantomOS_Lic.dat`.
- **📌 Bandeja del Sistema, Instancia Única y Persistencia:**
  - Minimizar o cerrar oculta la app en la bandeja del sistema (`tray-icon`) con estado en vivo; abrir de nuevo el ejecutable restaura la instancia activa mediante Mutex Win32 (`CreateMutexW`).
  - Guardado automático de Zoom, Auto-Potas y Combos en `%APPDATA%\PhantomOS_Config.ini`.

---

## 🗂️ Estructura del Proyecto

```text
phantom-os/
├── Cargo.toml                  # Workspace Rust (v2.0.3, LTO + strip + panic=abort en release)
├── Cargo.lock                  # Dependencias fijadas para builds reproducibles/offline
├── build_release.bat           # Tests unitarios + compilación release + empaquetado en dist/
├── assets/
│   ├── app.manifest            # Manifiesto UAC (requireAdministrator en release)
│   └── icon.ico                # Ícono embebido en ejecutable y bandeja
├── crates/
│   ├── phantom-core/           # Lógica pura Win32/NT sin dependencias de GUI
│   │   └── src/
│   │       ├── auth.rs         # HWID nativo + HMAC-SHA256 + PhantomOS_Lic.dat
│   │       ├── config.rs       # Constantes, presets y PhantomOS_Config.ini
│   │       ├── input.rs        # SendInput con scan codes + guard GetForegroundWindow
│   │       ├── lib.rs
│   │       ├── macros.rs       # Hook global WH_KEYBOARD_LL + Spammer + Combo L-CTRL
│   │       ├── winapi.rs       # ProcessHandle RAII, NT API, íconos, stealth y mutex
│   │       └── zoom.rs         # Escáner de floats y Zoom Lock (50ms)
│   ├── phantom-app/            # Interfaz gráfica (eframe/egui) + bandeja del sistema
│   │   ├── build.rs            # Embebe icon.ico y app.manifest en release
│   │   └── src/
│   │       ├── main.rs         # Instancia única y arranque del viewport
│   │       ├── state.rs        # Estado global, hilos y canal de logs
│   │       ├── theme.rs        # Paleta visual oscura
│   │       ├── tray.rs         # Bandeja del sistema y sincronización de camuflaje
│   │       ├── ui_login.rs     # Pantalla de activación por HWID
│   │       ├── ui_selector.rs  # Selector en vivo de procesos main.exe
│   │       └── ui_dashboard.rs # Panel principal (Macros & Zoom, Camuflaje, Logs)
│   └── phantom-keygen/         # Generador de licencias CLI / interactivo
│       └── src/main.rs
├── ARCHITECTURE.md             # Arquitectura técnica completa
├── CHANGELOG.md                # Historial de cambios
├── GUIDE.md                    # Manual de usuario y distribución
├── README.md                   # Este documento
└── LICENSE                     # Licencia MIT
```

---

## 🛠️ Desarrollo y Compilación

### Requisitos
- **Sistema Operativo:** Windows 10 / 11 (64-bit)
- **Toolchain:** Rust estable (`x86_64-pc-windows-msvc`) + Visual Studio Build Tools C++

### Pruebas Unitarias
```powershell
cargo test --offline
```
Ejecuta las 12 pruebas unitarias del workspace (`10` en `phantom-core` y `2` en `phantom-app`).

### Ejecución en Desarrollo
```powershell
cargo run -p phantom-app
```
> *Nota:* El manifiesto UAC (`requireAdministrator`) solo se incrusta en compilaciones `release` para facilitar `cargo test` y pruebas locales sin elevación. Si necesitas forzar UAC en desarrollo, define `PHANTOM_FORCE_UAC=1` antes de compilar.

### Compilación de Producción (Release)
Ejecuta el script automatizado desde la raíz:
```powershell
.\build_release.bat
```
O manualmente:
```powershell
cargo test --offline
cargo build --release --offline
```
El script genera en `dist\`:
- `dist\Phantom OS v2.0.3.exe` *(binario único distribuible al usuario final, ~4 MB)*
- `dist\phantom-keygen.exe` *(herramienta exclusiva del administrador)*

---

## 🔑 Emisión de Licencias (Solo Administrador)

1. Ejecuta `dist\phantom-keygen.exe` (doble clic para modo interactivo, o `.\dist\phantom-keygen.exe <HWID>` en terminal).
2. Ingresa el HWID de 16 caracteres mostrado al usuario al abrir `Phantom OS v2.0.3.exe`.
3. Entrega la llave generada (`XXXX-XXXX-XXXX-XXXX`) al usuario.

> **Importante:** Nunca distribuyas `phantom-keygen.exe`, `crates/` ni `target/` al cliente final.

---

## 💾 Archivos Persistidos en Tiempo de Ejecución

- **Licencia:** `%APPDATA%\PhantomOS_Lic.dat`
- **Configuración de usuario:** `%APPDATA%\PhantomOS_Config.ini`
- **Log en disco (opcional):** `phantom_zoom.log` *(desactivado por defecto; habilitable desde la pestaña `LOGS & DEBUG`)*

---

## 📄 Licencia

Este proyecto se distribuye bajo los términos de la [Licencia MIT](LICENSE).

# Guía Oficial de Uso y Distribución — Phantom OS

Esta guía describe cómo usar **`Phantom OS v2.0.3.exe`**, cómo emitir licencias con **`phantom-keygen.exe`**, cómo compilar y distribuir el proyecto, y cómo resolver problemas frecuentes.

---

## 1. Guía de Uso (Cliente Final)

### Paso 1: Ejecutar y conceder permisos (UAC)
1. Haz doble clic en **`Phantom OS v2.0.3.exe`**.
2. Windows solicitará permisos de Administrador (UAC). Haz clic en **"Sí"**. *(Necesario para leer/escribir la memoria de `main.exe` y capturar hotkeys globales).*

### Paso 2: Activar Licencia (solo la primera vez)
1. Al abrir por primera vez verás la pantalla **"SISTEMA BLOQUEADO - SE REQUIERE LICENCIA"**.
2. Copia tu **Hardware ID** (16 caracteres, por ejemplo `5366173E7AF44DA9`) usando el botón **Copiar**.
3. Envía ese código al administrador para recibir tu llave en formato `XXXX-XXXX-XXXX-XXXX`.
4. Pega la llave en el campo de texto y pulsa **ACTIVAR Y ENTRAR**.
   * La licencia se guarda automáticamente en `%APPDATA%\PhantomOS_Lic.dat` y no volverá a pedirse en ese equipo.

### Paso 3: Seleccionar el cliente de MU Online
1. Abre tu juego de MU Online (`main.exe`) e **ingresa al mundo con tu personaje** *(no inyectes en la pantalla de carga o selección de servidor)*.
2. En el selector verás la lista de procesos `main.exe` activos (se actualiza cada `2s`).
3. Pulsa **INYECTAR** en tu cliente.

---

### Paso 4: Funciones del Panel de Control

#### A. Pestaña `MACROS & ZOOM`
* **Control de Cámara (Zoom):**
  * Rango del deslizador: **`39.0`** (normal) hasta **`130.0`** (máximo alejamiento).
  * En la cabecera de la tarjeta verás en vivo el conteo **`Dirs: N`** y el estado **`LOCK ACTIVO`** / **`LOCK OFF`**.
  * **APLICAR:** Escanea la memoria del juego la primera vez, aplica el valor elegido y activa el bloqueo automático. *(Consejo: no muevas la rueda del ratón antes de pulsar `APLICAR` por primera vez, para que encuentre los valores por defecto `39.0` / `35.0`).*
  * **MANTENER / DETENER LOCK:** Mantiene el zoom fijo revisando cada `50ms` y escribiendo solo cuando el juego intenta revertirlo (warps/muerte). Si `main.exe` se cierra, se detiene automáticamente.
  * **RE-ESCANEAR:** Limpia las direcciones actuales y vuelve a escanear la memoria (útil si cambiaste de personaje o mapa).
  * **RESTAURAR:** Devuelve la cámara al valor por defecto (`39.0`).

* **Auto-Potas (Spammer):**
  1. Marca las teclas que deseas presionar (`Q`, `W`, `E`, `R`, `SPACE`).
  2. Ajusta el **Delay** (`0.01s` a `2.00s`; por defecto `0.20s`).
  3. Define la tecla **ON/OFF** (por defecto `F4`).
  4. Pulsa **GUARDAR CONFIGURACION** *(si la tecla no se reconoce, verás una advertencia en Logs)*.
  5. En el juego (con la ventana del juego en **primer plano**), presiona `F4` para encender o apagar el Auto-Potas.

* **Combo Rotativo:**
  1. Selecciona un perfil (`COMBO BK/SL (1.7s CD)`, `COMBO ELFA (Sin CD)`, `COMBO MAGO (Cancel en [4])`).
  2. Si lo deseas, edita las teclas, los delays por skill y la **Cancel Key** (tecla que desarma el combo automáticamente al presionarla).
  3. Pulsa **GUARDAR COMBO**.
  4. Activa la casilla **ON/OFF (L-CTRL)**.
  5. Dentro del juego (ventana en primer plano), **mantén presionado `Control Izquierdo` (`L-CTRL`)** para ejecutar la rotación; suéltalo para detenerla al instante.

#### B. Pestaña `CAMUFLAJE` y `MODO STEALTH`
* **MODO STEALTH (botón superior derecho):** Viene **activado al iniciar** (`WDA_EXCLUDEFROMCAPTURE`) para ocultar la ventana en capturas de pantalla, OBS o Discord. Puedes alternarlo cuando quieras.
* **CAMUFLAJE:**
  * Selecciona un nombre predefinido o una aplicación abierta marcada como **`[LIVE]`** (pulsa **REFRESCAR** si acabas de abrir la app).
  * Opcionalmente escribe un **Título personalizado** (si lo dejas vacío, se usa el nombre del disfraz seleccionado).
  * Pulsa **APLICAR CAMUFLAJE** (o **CAMBIAR DISFRAZ** si ya está activo) para disfrazar simultáneamente el título de ventana, el ícono de la barra de tareas y el **ícono/tooltip/menú de la bandeja del sistema**, extrayendo el ícono real desde la app en vivo o desde el `.exe` en Windows aunque esté cerrada.
  * Pulsa **RESTAURAR IDENTIDAD** para volver a `Phantom OS v2.0.3` (también se restaura al salir).

#### C. Bandeja del Sistema (System Tray), Persistencia y Logs
* **Instancia única:** Si vuelves a abrir `Phantom OS v2.0.3.exe` mientras ya está oculto en la bandeja, traerá al frente la ventana existente en lugar de duplicar el proceso.
* **Persistencia:** Tu último zoom, teclas/delay/hotkey de Auto-Potas y combos editados se guardan automáticamente en `%APPDATA%\PhantomOS_Config.ini`.
* Al pulsar la **`X`** o **minimizar**, Phantom OS **no se cierra**: se oculta en la bandeja del sistema (junto al reloj de Windows). Si no está camuflado, al pasar el cursor sobre el ícono verás el estado vivo (`ZoomLock`, `Potas`, `Combo`); si está camuflado, la bandeja solo muestra el disfraz.
* Para volver a mostrarlo: haz **doble clic** (o clic izquierdo) en el ícono de la bandeja, o clic derecho → **Mostrar Phantom OS** *(o **Mostrar `<Disfraz>`** si está camuflado)*.
* Para cerrarlo por completo: clic derecho en el ícono de la bandeja → **Salir** (libera hooks de teclado y handles de memoria).
* En **LOGS & DEBUG** ves los últimos 50 eventos y puedes activar opcionalmente **"Guardar phantom_zoom.log en disco"** (desactivado por defecto para no dejar archivos junto al ejecutable).

---

## 2. Emisión de Licencias (Solo Administrador)

Usa [`dist\phantom-keygen.exe`](dist/phantom-keygen.exe) exclusivamente en tu equipo:

* **Modo interactivo (doble clic):**
  1. Abre `dist\phantom-keygen.exe`.
  2. Pega el HWID que te envió el cliente (ej. `5366173E7AF44DA9`) y pulsa `Enter`.
  3. Copia la llave generada (`XXXX-XXXX-XXXX-XXXX`) y envíasela al cliente.
* **Modo terminal:**
  ```powershell
  .\dist\phantom-keygen.exe 5366173E7AF44DA9
  ```

---

## 3. Guía de Compilación y Distribución

### Cómo compilar una nueva versión
1. Cierra `Phantom OS v2.0.3.exe` por completo desde la bandeja del sistema (**clic derecho → Salir**), ya que si está abierto Windows bloqueará el reemplazo del archivo.
2. Ejecuta [`build_release.bat`](build_release.bat) desde la raíz del repositorio.
   * Corre todas las pruebas unitarias (`cargo test --offline`).
   * Compila en modo `--release` (LTO + strip + UAC manifest + `assets\icon.ico` embebidos).
   * Deja los binarios actualizados en `dist\`.

### Qué entregar al usuario final
* **SÍ distribuir:** Únicamente el archivo **`dist\Phantom OS v2.0.3.exe`** (~4 MB).
  * No requiere runtimes externos, DLLs ni instalador.
  * Compatible con Windows 10 / Windows 11 (64 bits).
  * *Nota:* Al no estar firmado con un certificado comercial EV, Windows SmartScreen o algunos Antivirus pueden mostrar advertencia la primera vez; recomienda añadir la carpeta donde lo guarden a exclusiones si su antivirus lo bloquea.
* **NUNCA distribuir al cliente:**
  * `phantom-keygen.exe` (es solo para ti).
  * El código fuente (`crates/`, `assets/`) ni `target/`.

---

## 4. Solución de Problemas Comunes

| Problema | Solución recomendada |
| :--- | :--- |
| **Auto-Potas o Combo no responden en el juego** | Verifica haber aceptado los permisos de Administrador (UAC) y que la ventana de MU Online (`main.exe`) esté **en primer plano** (activa). Phantom OS bloquea envíos fuera del juego para evitar *input bleeding*. |
| **El Zoom no aplica o se reinicia** | Inyecta Phantom OS **después** de entrar al mapa con tu personaje (no durante la pantalla de carga). Si moviste la rueda del ratón antes de aplicar por primera vez, usa **RE-ESCANEAR** o **RESTAURAR**. |
| **Windows Defender / Antivirus bloquea el `.exe`** | Al leer/escribir memoria de otro proceso sin firma EV comercial, algunos antivirus generan falsos positivos. Agrega la carpeta del ejecutable a las exclusiones del antivirus. |
| **No se puede sobrescribir `dist\Phantom OS v2.0.3.exe` al compilar** | Cierra por completo la aplicación desde la bandeja del sistema (**clic derecho → Salir**), ya que al pulsar `X` permanece minimizada en segundo plano. |

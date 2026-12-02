# Changelog - Phantom OS

Todas las versiones notables de este proyecto se documentarán en este archivo.

El formato está basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.0.0/) y este proyecto se adhiere a [Semantic Versioning](https://semver.org/lang/es/) (MAYOR.MENOR.PARCHE).

> [!WARNING]
> **Estado del proyecto (2026-12-02):** Proyecto abandonado y descontinuado definitivamente. La versión `v2.0.3` es la última publicación oficial y no habrá más desarrollo ni mantenimiento.

---

## [2.0.3 - Reorganización Rust] - 2026-12-02

### Cambiado (Changed)
- **Workspace Rust en la raíz del repositorio:** Promovido el workspace de Rust (`Cargo.toml`, `Cargo.lock`, `crates/`, `assets/`, `build_release.bat`) a la raíz del proyecto como única implementación oficial de Phantom OS.
- **Documentación unificada:** Actualizados `README.md`, `GUIDE.md`, `ARCHITECTURE.md` y `.gitignore` exclusivamente para el proyecto nativo en Rust.

### Eliminado (Removed)
- **Código y scripts legacy en Python:** Eliminado por completo el código fuente heredado (`src/`, `keygen.py`, `requirements.txt`, `build*.bat` y archivos de empaquetado/ofuscación asociados).

---

## [2.0.3 - Rust Native] - 2026-11-15

### Añadido (Added)
- **Reescritura Nativa en Rust:** Nuevo Cargo Workspace (`phantom-core`, `phantom-app`, `phantom-keygen`) compilado directamente para `x86_64-pc-windows-msvc` sin runtime de Python (~4 MB con LTO y strip).
- **Interfaz Nativa (`eframe` / `egui`):** Flujo completo (`Login` → `Selector` → `Dashboard`) con tema oscuro, feedback visual de guardado, conteo en vivo de direcciones (`Dirs: N`) y estado de bloqueo (`LOCK ACTIVO` / `LOCK OFF`).
- **Capa Win32 / NT Native API con RAII (`phantom-core/src/winapi.rs`):** `ProcessHandle` con cierre automático vía `NtClose`, `NtOpenProcess`, `NtReadVirtualMemory`, `NtWriteVirtualMemory`, `NtProtectVirtualMemory`, enumeración `CreateToolhelp32Snapshot`, extracción de íconos en vivo o desde `.exe` (`ExtractIconExW`) y protección `WDA_EXCLUDEFROMCAPTURE` activada al inicio.
- **Bandeja del Sistema e Instancia Única (`tray-icon` + `CreateMutexW`):** Ocultamiento a bandeja al cerrar/minimizar, tooltip con estado vivo (`ZoomLock`, `Potas`, `Combo`), sincronización completa de camuflaje en bandeja (ícono, tooltip y menú) y restauración automática si se intenta abrir una segunda instancia.
- **Persistencia de Configuración (`%APPDATA%\PhantomOS_Config.ini`):** Guardado y carga automática del último zoom, configuración de Auto-Potas y combos personalizados.
- **HWID Nativo sin `wmic`:** Obtención de identificador estable combinando `MachineGuid` del Registro y serial de volumen `C:\` (`GetVolumeInformationW`), firmado con implementación RFC 2104 de `HMAC-SHA256`.
- **Generador Nativo (`phantom-keygen`) y Automatización (`build_release.bat`):** Script de build con ejecución automática de las 12 pruebas unitarias (`cargo test --offline`) y manifiesto UAC embebido en builds `release`.
- **Logs Opcionales en Disco:** Interruptor en `LOGS & DEBUG` para habilitar/deshabilitar la escritura de `phantom_zoom.log` (desactivado por defecto).

---

## [2.0.3] - 2026-09-11

### Corregido (Fixed)
- **Camuflaje (Stealth):** Solucionado un problema en Windows 11 donde el ícono y el nombre de la barra de tareas no se actualizaban al aplicar un disfraz, mejorando además la obtención del `HWND` principal.

---

## [2.0.2] - 2026-09-11

### Cambiado (Changed)
- **Presets de Combo:** Reajustado el perfil `COMBO BK/SL` (`1.7s CD`) a una rotación de 3 teclas (`1`, `2`, `3`) con delay de `1.1s` en el tercer paso.

---

## [2.0.1] - 2026-09-11

### Corregido (Fixed)
- **MacroEngine:** Solucionado un error donde el *Spammer (Auto-Potas)* no se activaba al presionar su hotkey (ej. `F4`), añadiendo bloqueo de activación y cooldown de `300ms` contra rebotes.

---

## [2.0.0] - 2026-09-11

### Añadido (Added)
- **Separación UI / Core y NT Native API:** Rediseño completo de arquitectura con acceso a memoria vía `NtReadVirtualMemory` / `NtWriteVirtualMemory` y mantenimiento continuo cada `50ms`.
- **Stealth y Camuflaje:** Invisibilidad anti-capturas mediante `WDA_EXCLUDEFROMCAPTURE` y suplantación de ventana e ícono.
- **Macro Engine:** Auto-Potas y Combos Rotativos usando simulación por hardware (`SendInput`) y hooks globales.
- **Seguridad (Auth):** Validación de licencias ligada a HWID con `HMAC-SHA256`.

### Eliminado (Removed)
- Eliminado el módulo experimental *Range Hack* y la dependencia de `PostMessageW` en favor de `SendInput`.

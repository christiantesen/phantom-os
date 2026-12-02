@echo off
cd /d "%~dp0"

set CARGO_EXE=cargo
where cargo >nul 2>&1
if %ERRORLEVEL% neq 0 (
    if exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
        set "CARGO_EXE=%USERPROFILE%\.cargo\bin\cargo.exe"
    ) else (
        echo [ERROR] No se encontro cargo en PATH ni en %USERPROFILE%\.cargo\bin
        pause
        exit /b 1
    )
)

echo ========================================================
echo  Phantom OS (Rust Native) - Release Build
echo ========================================================
echo.

"%CARGO_EXE%" test --offline
if %ERRORLEVEL% neq 0 (
    echo [ERROR] Fallaron las pruebas unitarias.
    if "%1"=="" pause
    exit /b 1
)

"%CARGO_EXE%" build --release --offline
if %ERRORLEVEL% neq 0 (
    echo [ERROR] Compilacion release fallida.
    if "%1"=="" pause
    exit /b 1
)

if not exist "dist" mkdir "dist"
copy /Y "target\release\phantom-app.exe" "dist\Phantom OS v2.0.3.exe" >nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] No se pudo copiar a dist\Phantom OS v2.0.3.exe ^(cierra el programa o la bandeja del sistema e intenta de nuevo^).
    if "%1"=="" pause
    exit /b 1
)
copy /Y "target\release\phantom-keygen.exe" "dist\phantom-keygen.exe" >nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] No se pudo copiar a dist\phantom-keygen.exe ^(cierra el programa e intenta de nuevo^).
    if "%1"=="" pause
    exit /b 1
)

echo.
echo ========================================================
echo  BUILD EXITOSO
echo  Cliente : dist\Phantom OS v2.0.3.exe
echo  Keygen  : dist\phantom-keygen.exe
echo ========================================================
for %%F in ("dist\Phantom OS v2.0.3.exe") do echo  Tamanio cliente: %%~zF bytes
echo.
if "%1"=="" pause

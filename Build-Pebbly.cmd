@echo off
setlocal
pushd "%~dp0" || exit /b 1
set "PEBBLY_VERSION=1.1.0"
set "CARGO_TARGET_DIR=%CD%\target"
set "PEBBLY_SETUP_PAYLOAD="
title Pebbly+ v1.1.0 - Build installer
where cargo >nul 2>nul
if errorlevel 1 (
    echo Please install Rust stable for Windows MSVC and Visual Studio C++ Build Tools first.
    goto fail
)
echo [1/2] Building Pebbly+ %PEBBLY_VERSION% and Settings. The first build downloads dependencies.
cargo build --profile quick --locked -j 2 --bin pebbly --bin pebbly-settings
if errorlevel 1 goto fail
set "PEBBLY_SETUP_PAYLOAD=%CARGO_TARGET_DIR%\quick"
if not exist "%PEBBLY_SETUP_PAYLOAD%\pebbly.exe" goto fail
if not exist "%PEBBLY_SETUP_PAYLOAD%\pebbly-settings.exe" goto fail
echo [2/2] Packing both applications into Pebbly+ Setup...
cargo build --profile quick --locked -j 2 -p pebbly-setup
if errorlevel 1 goto fail
if not exist "%PEBBLY_SETUP_PAYLOAD%\pebbly-setup.exe" goto fail
echo.
echo Ready. Open target\quick\pebbly-setup.exe to install Pebbly+ %PEBBLY_VERSION%.
echo No installation has been started.
popd
pause
exit /b 0
:fail
echo Build failed. Check the error above. Nothing was installed.
popd
pause
exit /b 1

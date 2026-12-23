@echo off
setlocal
cd /d "%~dp0.."
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=%CD%\target"
if not exist "%CARGO_TARGET_DIR%" mkdir "%CARGO_TARGET_DIR%"
rc.exe /nologo /fo "%CARGO_TARGET_DIR%\wizard.res" scripts\wizard.rc || exit /b 1
cargo rustc --locked --release --bin wizlab -- -C "link-arg=%CARGO_TARGET_DIR%\wizard.res" || exit /b 1
echo "%CARGO_TARGET_DIR%\release\wizlab.exe"

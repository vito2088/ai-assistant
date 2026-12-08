@echo off
setlocal
title Desktop Assistant (Dev)
pushd "%~dp0" || exit /b 1

where npm.cmd >nul 2>&1
if errorlevel 1 (
  echo Node.js with npm is required.
  goto failed
)
where cargo.exe >nul 2>&1
if errorlevel 1 (
  echo Rust with Cargo is required.
  goto failed
)

if not exist "node_modules\@tauri-apps\cli\package.json" (
  call npm.cmd ci
  if errorlevel 1 goto failed
)

if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=%LOCALAPPDATA%\my-assistant-dev\target"
if not defined CARGO_PROFILE_DEV_DEBUG set "CARGO_PROFILE_DEV_DEBUG=0"
call npm.cmd run dev:desktop
if errorlevel 1 goto failed
popd
exit /b 0

:failed
echo.
echo Development startup failed. See the error above.
pause
popd
exit /b 1

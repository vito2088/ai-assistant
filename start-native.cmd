@echo off
setlocal
title Desktop Assistant (Native)
pushd "%~dp0native" || exit /b 1
if not defined RUSTUP_TOOLCHAIN if /i "%PROCESSOR_ARCHITECTURE%"=="AMD64" set "RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc"
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=%LOCALAPPDATA%\my-assistant-native\target"
if not defined NODE_BINARY if defined NVM_HOME if exist "%NVM_HOME%\installs" (
  node --version >nul 2>nul || for /d %%V in ("%NVM_HOME%\installs\v*") do if exist "%%V\node.exe" set "NODE_BINARY=%%V\node.exe"
)
if not exist "..\node_modules\esbuild\package.json" (
  echo Run npm ci at the repository root before building native web panels.
  popd
  exit /b 1
)
cargo run --locked -- %*
set "code=%errorlevel%"
popd
if not "%code%"=="0" pause
exit /b %code%

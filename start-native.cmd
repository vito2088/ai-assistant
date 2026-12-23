@echo off
setlocal
title Desktop Assistant (Native)
pushd "%~dp0native" || exit /b 1
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=%LOCALAPPDATA%\my-assistant-native\target"
cargo run --locked -- %*
set "code=%errorlevel%"
popd
if not "%code%"=="0" pause
exit /b %code%

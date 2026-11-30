@echo off
setlocal
set CARGO_TARGET_DIR=C:\myprogram\code\py03\target-longrun-gate
set CARGO_NET_OFFLINE=true
cd /d "%~dp0.."
cargo test --lib --offline -q
if errorlevel 1 exit /b 1
if exist "workflow\campaign-done3" exit /b 0
exit /b 3

@echo off
setlocal
cd /d "%~dp0.."
claude -p "Read PROMPT3.md in the current directory and follow it exactly for one round. Do only the current stage, update PROGRESS3.md, then stop." --permission-mode bypassPermissions --model deepseek-v4.1-flash

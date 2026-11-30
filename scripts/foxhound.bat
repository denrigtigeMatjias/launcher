@echo off
rem foxhound.bat - builds foxhound's own launcher and starts the title through it.
rem
rem The repo's own steps (README.md, "Build it yourself instead"):
rem   git clone https://github.com/readmet3xt-lab/foxhound
rem   cd foxhound
rem   .\scripts\build-launcher.ps1 -Package
rem and then start Foxhound.exe in target\foxhound-windows-x64.
rem
rem The launcher does the clone and makes it the working folder, and gives us
rem %GAME_DIR% and %REPO_DIR%. Whatever "args" says in repos.json is passed on
rem to Foxhound.exe: --play starts the game at once with its saved settings
rem instead of opening its window.
setlocal

rem cargo must run inside the clone, or it builds whatever workspace the
rem working folder happens to sit in. The launcher starts us there already;
rem this makes the script stand on its own.
cd /d "%REPO_DIR%" || exit /b 1

if not exist "%GAME_DIR%\" (
    echo The game folder "%GAME_DIR%" is not there.
    echo Point it at the folder holding your copy of the title.
    exit /b 2
)

rem -Package builds both halves: Foxhound.exe with the C# compiler Windows
rem already has, and victory.exe with cargo (profile dist, its own target
rem folder), into target\foxhound-windows-x64. 10 to 15 minutes the first
rem time; after that cargo has next to nothing to do.
echo Building foxhound ^(the first run takes a while^)...
powershell -NoProfile -ExecutionPolicy Bypass -File "%REPO_DIR%\scripts\build-launcher.ps1" -Package
if errorlevel 1 (
    echo Build failed, see above. No cargo at all? Install Rust: https://rustup.rs
    exit /b 1
)

set "out=%REPO_DIR%\target\foxhound-windows-x64"
if not exist "%out%\Foxhound.exe" (
    echo The build left no Foxhound.exe in "%out%".
    exit /b 1
)

rem --game takes a folder and finds the title's executable inside it, so
rem foxhound does not ask for it. Its window holds the settings this fork is
rem about (resolution, DLSS, frame generation), and its Play button starts the
rem game. No "start": cmd waits for Foxhound.exe, which waits for the game.
"%out%\Foxhound.exe" --game "%GAME_DIR%" %*
exit /b %ERRORLEVEL%

@echo off
rem victory-nvidia.bat - starts the title on the NVIDIA RTX fork.
rem
rem The repo's own steps (README.md, "How to run it"):
rem   git clone <repo>
rem   cd VIctory-NVIDIA
rem   copy victory.example.toml victory.toml     # then set game_dir to your dump
rem   .\Get-NVIDIA-DLSS.cmd                      # once: NVIDIA's DLSS files, ~70 MB
rem   scripts\play-nvidia.ps1 -Exe <path of your copy's executable>
rem
rem No build step here on purpose: play-nvidia.ps1 builds the layer itself the
rem first time, which takes a few minutes.
rem
rem The launcher does the clone and gives us %GAME_DIR% and %REPO_DIR%. %1 is
rem the title's executable name inside the game folder, from "args".
setlocal

rem Stand on our own feet rather than rely on the working folder.
cd /d "%REPO_DIR%" || exit /b 1

set "exe=%~1"
if "%exe%"=="" set "exe=game_scarlett_master.exe"
if not exist "%GAME_DIR%\%exe%" (
    echo %exe% is not in "%GAME_DIR%".
    echo Point the game folder at your own dump of the title.
    exit /b 2
)

rem The fork reads victory.toml from the repo root. Its paths must point
rem outside the repo, and VICTORY_GAME_DIR below takes precedence over the
rem file's game_dir, so the copied example is enough to start from.
if not exist "%REPO_DIR%\victory.toml" (
    copy /y "%REPO_DIR%\victory.example.toml" "%REPO_DIR%\victory.toml" >nul
    echo Made %REPO_DIR%\victory.toml. Edit it for the optional paths ^(cache, data^).
)

rem NVIDIA's DLSS and frame generation files, once, into nvidia-sdk\ here.
rem Get-NVIDIA-DLSS.cmd would do it, but it ends with "pause" and there is
rem nobody here to press a key, so run what it runs.
if not exist "%REPO_DIR%\nvidia-sdk\Streamline\bin\x64\sl.interposer.dll" (
    echo Getting NVIDIA's DLSS files, about 70 MB, once. Their licences are saved beside them.
    powershell -NoProfile -ExecutionPolicy Bypass -File "%REPO_DIR%\scripts\get-nvidia-sdks.ps1"
    if errorlevel 1 echo Could not get them. The game still runs, with its own upscaling and no frame generation.
)

rem play-nvidia.ps1 keeps VICTORY_GAME_DIR and the other path variables and
rem replaces the rest with the settings this fork is tuned for.
set "VICTORY_GAME_DIR=%GAME_DIR%"

rem -ExecutionPolicy Bypass: a freshly cloned .ps1 is unsigned. -File keeps the
rem launcher waiting on PowerShell, which waits on the game. Add options here
rem (-FrameGen, -Dlss balanced, -SeriesS…) or make an entry per set of them.
powershell -NoProfile -ExecutionPolicy Bypass -File "%REPO_DIR%\scripts\play-nvidia.ps1" -Exe "%GAME_DIR%\%exe%"
exit /b %ERRORLEVEL%

@echo off
setlocal
set "SRC=%~dp0flowgorithm-rust.exe"
set "DEST=%LOCALAPPDATA%\FlowgorithmRust"

if not exist "%SRC%" (
    echo Errore: flowgorithm-rust.exe non trovato nella cartella corrente.
    pause
    exit /b 1
)

if not exist "%DEST%" mkdir "%DEST%"
copy /Y "%SRC%" "%DEST%\flowgorithm-rust.exe" >nul

powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$ws = New-Object -ComObject WScript.Shell; " ^
  "$s1 = $ws.CreateShortcut([Environment]::GetFolderPath('Desktop') + '\Flowgorithm Rust.lnk'); " ^
  "$s1.TargetPath = '%DEST%\flowgorithm-rust.exe'; " ^
  "$s1.WorkingDirectory = '%DEST%'; " ^
  "$s1.Save(); " ^
  "$s2 = $ws.CreateShortcut([Environment]::GetFolderPath('Programs') + '\Flowgorithm Rust.lnk'); " ^
  "$s2.TargetPath = '%DEST%\flowgorithm-rust.exe'; " ^
  "$s2.WorkingDirectory = '%DEST%'; " ^
  "$s2.Save();"

echo.
echo Installazione completata in %DEST%
echo Creati i collegamenti sul Desktop e nel Menu Start!
echo.
pause

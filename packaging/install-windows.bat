@echo off
setlocal
set "SRC=%~dp0flowgorithm-rust.exe"
set "ICON=%~dp0icon.ico"
set "DEST=%LOCALAPPDATA%\FlowgorithmRust"

if not exist "%SRC%" (
    echo Errore: flowgorithm-rust.exe non trovato nella cartella corrente.
    pause
    exit /b 1
)

if not exist "%DEST%" mkdir "%DEST%"
copy /Y "%SRC%" "%DEST%\flowgorithm-rust.exe" >nul
if exist "%ICON%" copy /Y "%ICON%" "%DEST%\icon.ico" >nul

rem Crea disinstallatore rapido
(
  echo @echo off
  echo del /F /Q "%%USERPROFILE%%\Desktop\Flowgorithm Rust.lnk" 2^>nul
  echo del /F /Q "%%APPDATA%%\Microsoft\Windows\Start Menu\Programs\Flowgorithm Rust.lnk" 2^>nul
  echo reg delete "HKCU\Software\Classes\.fprg" /f 2^>nul
  echo reg delete "HKCU\Software\Classes\FlowgorithmRust.fprg" /f 2^>nul
  echo reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FlowgorithmRust" /f 2^>nul
  echo rmdir /S /Q "%DEST%" 2^>nul
  echo echo Flowgorithm Rust disinstallato.
  echo pause
) > "%DEST%\uninstall.bat"

rem Collegamenti Desktop e Menu Start con icona
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$ws = New-Object -ComObject WScript.Shell; " ^
  "$s1 = $ws.CreateShortcut([Environment]::GetFolderPath('Desktop') + '\Flowgorithm Rust.lnk'); " ^
  "$s1.TargetPath = '%DEST%\flowgorithm-rust.exe'; " ^
  "$s1.WorkingDirectory = '%DEST%'; " ^
  "if (Test-Path '%DEST%\icon.ico') { $s1.IconLocation = '%DEST%\icon.ico'; } " ^
  "$s1.Save(); " ^
  "$s2 = $ws.CreateShortcut([Environment]::GetFolderPath('Programs') + '\Flowgorithm Rust.lnk'); " ^
  "$s2.TargetPath = '%DEST%\flowgorithm-rust.exe'; " ^
  "$s2.WorkingDirectory = '%DEST%'; " ^
  "if (Test-Path '%DEST%\icon.ico') { $s2.IconLocation = '%DEST%\icon.ico'; } " ^
  "$s2.Save();"

rem Associazione file .fprg (senza privilegi amministratore) e voce in App e funzionalita
reg add "HKCU\Software\Classes\.fprg" /ve /d "FlowgorithmRust.fprg" /f >nul
reg add "HKCU\Software\Classes\FlowgorithmRust.fprg" /ve /d "Diagramma Flowgorithm" /f >nul
reg add "HKCU\Software\Classes\FlowgorithmRust.fprg\DefaultIcon" /ve /d "\"%DEST%\icon.ico\"" /f >nul
reg add "HKCU\Software\Classes\FlowgorithmRust.fprg\shell\open\command" /ve /d "\"%DEST%\flowgorithm-rust.exe\" \"%%1\"" /f >nul

reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FlowgorithmRust" /v "DisplayName" /d "Flowgorithm Rust" /f >nul
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FlowgorithmRust" /v "DisplayIcon" /d "%DEST%\icon.ico" /f >nul
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FlowgorithmRust" /v "UninstallString" /d "\"%DEST%\uninstall.bat\"" /f >nul
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FlowgorithmRust" /v "Publisher" /d "@nicsolas" /f >nul

echo.
echo Installazione completata in %DEST%!
echo  - Collegamenti con icona creati sul Desktop e nel Menu Start
echo  - File .fprg associati a Flowgorithm Rust
echo  - Aggiornamenti automatici da GitHub attivi nell'app
echo.
pause

@echo off
rem Crea dist\Brota.exe (un solo archivo). Al abrirlo se instala o se actualiza solo.
cd /d "%~dp0"
.venv\Scripts\pyinstaller.exe --noconfirm --onefile --windowed --name Brota --icon "%~dp0brota.ico" --version-file "%~dp0version.txt" ^
  --add-data "%~dp0index.html;." --add-data "%~dp0manifest.json;." --add-data "%~dp0hoja.png;." --add-data "%~dp0inter.woff2;." --add-data "%~dp0inter-OFL.txt;." ^
  --collect-submodules yt_dlp --collect-all yt_dlp_ejs --distpath dist --workpath build --specpath build app.py

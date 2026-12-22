@echo off
rem Ouvre ORIGIN OS dans une fenetre. Un fichier .nova depose sur ce fichier rejoint ses programmes.
rem Le travail est fait par outils\ouvrir.py. Pas d'accent ici : cmd les afficherait mal.
setlocal
set "PYTHON=py -3"
%PYTHON% --version >nul 2>nul || set "PYTHON=python"
%PYTHON% --version >nul 2>nul || (
    echo Python 3 est introuvable. Pour l'installer : winget install Python.Python.3.12
    pause
    exit /b 1
)
%PYTHON% "%~dp0outils\ouvrir.py" %*
if errorlevel 1 (
    pause
    exit /b 1
)

@echo off
rem Builds the piece that enters the Explorer, its copy for tests and the stand-in, into build\tap.
setlocal
set "PATH=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer;%PATH%"
for /f "usebackq delims=" %%i in (`vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set VS=%%i
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
cd /d "%~dp0.."
if not exist build\tap mkdir build\tap
set F=/nologo /std:c++20 /EHsc /O1 /MT /W4 /wd4100 /DUNICODE /DNOMINMAX /DWIN32_LEAN_AND_MEAN /I tap
cl %F% /LD tap\tap.cpp /Fobuild\tap\ /Fe:build\tap\soleira_tap.dll /link /DEF:tap\tap.def WindowsApp.lib ole32.lib user32.lib gdi32.lib /OPT:REF /OPT:ICF || exit /b 1
if "%1"=="test" (
  cl %F% /DSOLEIRA_TEST /LD tap\tap.cpp /Fobuild\tap\test_ /Fe:build\tap\soleira_tap_test.dll /link /DEF:tap\tap.def WindowsApp.lib ole32.lib user32.lib gdi32.lib || exit /b 1
  cl %F% tap\test\host.cpp /Fobuild\tap\ /Fe:build\tap\host.exe /link WindowsApp.lib user32.lib ole32.lib /MANIFEST:EMBED /MANIFESTINPUT:tap\test\host.manifest || exit /b 1
)

#!/bin/sh
# Runs something inside the Sandbox that is already open and prints its answer.
#   tools/in-sandbox.sh selfie            the proof, with that order
#   tools/in-sandbox.sh @tools/x.ps1 a b  a script, that finds everything in C:\\soleira\\out
# (the Sandbox must have been opened by tools/sandbox.ps1 -Battery open, or by any other battery: OUT=name)
cd "$(dirname "$0")/.." || exit 1
out=build/sandbox/${OUT:-open}
cp tools/sandbox/dock.ps1 build/Soleira.exe build/soleira-proof.exe build/tap/soleira_tap.dll tools/sandbox/common.ps1 tools/sandbox/soleira.ps1 tools/sandbox/window.ps1 tools/sandbox/stage.ps1 $out/ 2>/dev/null
rm -f $out/now.txt $out/diary.txt
export MSYS2_ARG_CONV_EXCL='*'
case "$1" in
@*) cp "${1#@}" $out/now.ps1; shift; what="powershell -ExecutionPolicy Bypass -File now.ps1 $*" ;;
*) what="soleira-proof.exe $*" ;;
esac
wsb.exe exec --id "$(wsb.exe list | tr -d '\r\n ')" -r ExistingLogin -c "cmd /c cd /d C:\\soleira\\out && $what > now.txt 2>&1 & copy /y C:\\soleira-diary\\diary.txt diary.txt > nul 2>&1"
cat $out/now.txt

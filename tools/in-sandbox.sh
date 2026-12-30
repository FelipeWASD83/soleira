#!/bin/sh
# Runs the proof inside the Sandbox that is already open and prints its answer: tools/in-sandbox.sh selfie
# (the Sandbox must have been opened by tools/sandbox.ps1 -Battery together)
cd "$(dirname "$0")/.." || exit 1
out=build/sandbox/together
cp build/soleira-proof.exe build/tap/soleira_tap.dll $out/
rm -f $out/now.txt
export MSYS2_ARG_CONV_EXCL='*'
wsb.exe exec --id "$(wsb.exe list | tr -d '\r\n ')" -r ExistingLogin -c "cmd /c cd /d C:\\soleira\\out && soleira-proof.exe $* > now.txt 2>&1"
cat $out/now.txt

#!/bin/sh
# The piece against the stand-in: hides, gives back the exact value, twice, with a crash, with a crash and an instant return.
cd "$(dirname "$0")/.." || exit 1
P=build/soleira-proof.exe; [ -n "$1" ] && P="$1"
D="$(cygpath -w "$PWD/build/tap/soleira_tap_test.dll")"
build/tap/host.exe > build/tap/host.log & H=$!
sleep 1.5
go() { "$P" bare seconds=0.5 "dll=$D" window=SoleiraStandIn "$@"; }
go; go die; go die; go
for i in 1 2 3 4 5 6 7 8; do go die > /dev/null; done
sleep 1
echo "--- what the stand-in saw"; sort build/tap/host.log | uniq -c; echo "last: $(tail -1 build/tap/host.log)"
kill $H

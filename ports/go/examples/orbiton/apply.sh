#!/bin/sh
# apply.sh: adds the Digital Rain background to an Orbiton checkout.
#
#   sh apply.sh /path/to/orbiton           then: cd /path/to/orbiton/v2 && go build -o o .
#
# Needs: git, Go 1.26 or newer, an Orbiton checkout (tested on commit
# 7f656ae). It copies backdrop.go into v2/ and the Go core into v2/bgcore/,
# then applies orbiton.patch (two one-line hooks). Nothing is downloaded:
# the core is part of Orbiton's own module.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
ports=$(cd "$here/../../.." && pwd)
o=${1:?usage: sh apply.sh /path/to/orbiton}
v2="$o/v2"
[ -f "$v2/highlight.go" ] || { echo "no Orbiton v2 source in $o" >&2; exit 1; }
mkdir -p "$v2/bgcore"
cp "$here/backdrop.go" "$v2/backdrop.go"
cp "$ports/go/bgcore/bgcore.go" "$v2/bgcore/bgcore.go"
(cd "$o" && git apply "$here/orbiton.patch")
echo "Done. Build with: cd $v2 && go build -o o ."
echo "Run with:        ORBITON_RAIN=1 ./o somefile      (or a colour such as ff4dc4, or rainbow)"

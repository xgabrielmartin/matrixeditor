#!/bin/sh
# apply.sh: adds the Digital Rain background to nano's source.
#
#   sh apply.sh /path/to/nano-9.3    then: cd /path/to/nano-9.3 && ./configure && make
#
# Needs: patch (part of every Unix) and nano's source unpacked from the 9.3
# release (nano-9.3.tar.xz; a git checkout lacks the generated build files
# the patch touches). It copies backdrop.c and the C core (bgcore.c,
# bgcore.h) into src/ and applies nano.patch. Nothing is downloaded.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
ports=$(cd "$here/../../.." && pwd)
n=${1:?usage: sh apply.sh /path/to/nano-9.3}
[ -f "$n/src/winio.c" ] && [ -f "$n/src/Makefile.in" ] || { echo "no nano release source in $n" >&2; exit 1; }
cp "$here/backdrop.c" "$ports/c/bgcore.c" "$ports/c/bgcore.h" "$n/src/"
(cd "$n" && patch -p1 < "$here/nano.patch")
echo "Done. Build with: cd $n && ./configure && make"
echo "Run with:        NANO_DIGITAL_RAIN=on src/nano somefile"

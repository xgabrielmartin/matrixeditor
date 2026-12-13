#!/bin/sh
# apply.sh: adds the Digital Rain background to a Kakoune checkout.
#
#   sh apply.sh /path/to/kakoune     then: cd /path/to/kakoune && make
#
# Needs: git, a Kakoune checkout (tested on commit 4599227) and the
# compiler Kakoune needs. It copies backdrop.hh and the C++ core
# (bgcore.hpp) into src/ and applies kakoune.patch. Nothing is downloaded.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
ports=$(cd "$here/../../.." && pwd)
k=${1:?usage: sh apply.sh /path/to/kakoune}
[ -f "$k/src/terminal_ui.cc" ] || { echo "no Kakoune source in $k" >&2; exit 1; }
cp "$here/backdrop.hh" "$ports/cpp/bgcore.hpp" "$k/src/"
(cd "$k" && git apply "$here/kakoune.patch")
echo "Done. Build with: cd $k && make"
echo "Then in kakrc:   set-option global ui_options digitalrain=on"

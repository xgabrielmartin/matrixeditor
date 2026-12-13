#!/bin/sh
# apply.sh: adds the Digital Rain background to libt3widget, the library
# Tilde draws its windows with.
#
#   sh apply.sh /path/to/libt3widget-1.2.2
#   then build and install libt3widget as usual (see INSTALL.md):
#   cd /path/to/libt3widget-1.2.2 && ./configure && make && make install
#
# Needs: patch (part of every Unix) and libt3widget's 1.2.2 release source
# (libt3widget-1.2.2.tar.bz2). It copies backdrop.h and the C++ core
# (bgcore.hpp) into src/widgets/ and applies libt3widget.patch. Nothing is
# downloaded.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
ports=$(cd "$here/../../.." && pwd)
t=${1:?usage: sh apply.sh /path/to/libt3widget-1.2.2}
[ -f "$t/src/widgets/editwindow.cc" ] || { echo "no libt3widget source in $t" >&2; exit 1; }
cp "$here/backdrop.h" "$ports/cpp/bgcore.hpp" "$t/src/widgets/"
(cd "$t" && patch -p1 < "$here/libt3widget.patch")
echo "Done. Build and install libt3widget, then run Tilde with: TILDE_DIGITAL_RAIN=on tilde somefile"

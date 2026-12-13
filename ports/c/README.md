# Digital Rain: the C port

C99 with only the C standard library (`math.h` for `sin`, `exp`, `pow`, `sqrt`). Two files: `bgcore.h` and `bgcore.c`; copy them into your editor.

Build with `-ffp-contract=off`, or the compiler may fuse multiply-adds and round differently from the spec.

```c
#include "bgcore.h"

bg_rain *r = bg_rain_new(seed);
bg_cell *cells = malloc(sizeof *cells * cols * rows);
bg_rain_resize(r, cols, rows);
/* every 1/24 s: */
if (bg_rain_advance(r, dt, speed))
    bg_rain_paint(r, theme_bg, BG_RAIN_DEFAULT, intensity, cells); /* or BG_RAIN_RAINBOW */
```

The comment at the top of the core says what your editor must provide and
how one frame goes; `../SPEC.md` has the exact rules.

## Test

`make test` builds and runs the golden test. `make golden` rewrites the golden frames, only after a deliberate change to `SPEC.md`. `make demo` builds a terminal demo.

## Examples

See `examples/`: each folder has a README that says how far that editor's
API lets the background go and whether the example was built and run.

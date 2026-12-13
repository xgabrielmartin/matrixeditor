# Digital Rain: the C++ port

Header-only C++17, standard library only: copy `bgcore.hpp`.

Build with `-ffp-contract=off`, or the compiler may fuse multiply-adds and round differently from the spec.

```cpp
#include "bgcore.hpp"

bgcore::Rain rain(seed);
std::vector<bgcore::Cell> cells;
rain.resize(cols, rows);
if (rain.advance(dt, speed)) rain.paint(theme_bg, bgcore::RAIN_DEFAULT, intensity, cells);
```

The comment at the top of the core says what your editor must provide and
how one frame goes; `../SPEC.md` has the exact rules.

## Test

`make test` builds and runs the golden test.

## Examples

See `examples/`: each folder has a README that says how far that editor's
API lets the background go and whether the example was built and run.

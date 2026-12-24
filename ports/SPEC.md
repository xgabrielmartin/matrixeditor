# Digital Rain background: the spec

**Digital Rain** (and **Rainbow Rain**) is the background of Matrix Editor
(`me`): columns of falling glyphs with a bright head and a fading tail,
behind the text.

Every port in this folder (C, C++, Lua, Rust, Go) implements this document
and nothing more. Each port must reproduce the golden frames in
`shared/golden/` exactly; see "Golden frames" at the end.

The editor itself does not use this code. Where a port and the editor
differ, it is only in the points listed under "Differences from the
editor".

## 1. The model

A background is a grid of `cols x rows` terminal cells. Each frame the
editor asks it for one *cell* per screen position:

```
cell = { ch: Unicode code point, fg: 0xRRGGBB, bg: 0xRRGGBB }
```

An empty cell is `{ ' ', base, base }`, where `base` is the editor theme's
background colour. A port never draws text: it says what goes *behind*
the text, and the line rule (section 4) says which cells the editor should
leave to the background.

The background has two user settings, each a level from 1 to 10:

* **Intensity** (`STRENGTH`, how far colours move from `base` towards their
  full colour): `0.05, 0.09, 0.14, 0.20, 0.27, 0.35, 0.45, 0.57, 0.75, 1.0`
* **Speed** (a multiplier on time), table given below. Levels outside
  1..10 are clamped.

The driver calls `advance(dt, speed_level)` with the wall-clock seconds since
the last call, then `paint(...)`. `advance` returns whether anything visible
changed, so the editor can skip redraws. The editor calls it 24 times a
second (`1/24` s); any rate works.

## 2. Shared helpers

All arithmetic is IEEE-754 **double** precision. C and C++ builds must turn
off floating-point contraction (`-ffp-contract=off`), since a fused
multiply-add rounds differently.

### round

`round(v) = floor(v + 0.5)`. It is only used on non-negative values.

### mix(a, b, t)

Blend two `0xRRGGBB` colours: `t` is clamped to `0..1`, then for each
channel `round(x + (y - x) * t)`, with `x` from `a` and `y` from `b`.

### hash01(seed, a, b) -> [0, 1)

Every random choice comes from this one stateless hash, built only from
integer `+`, `*`, `%` and `floor` division on values below 2^53. That
makes it exact in every language, including Lua 5.1 and LuaJIT, which have
only doubles and no bit operations.

```
P = 67108859                       # a prime just under 2^26
mix(h):  h = h % P
         h = (h * h + 11) % P
         h = (h * 40503 + floor(h / 4093) + 7) % P
         h = (h * h + 23) % P
         return h
hash01(seed, a, b) = mix(mix(mix(seed) + a) + b * 977 + 1) / P
```

`seed`, `a` and `b` are non-negative integers. Seeds are `0 .. 2^31 - 1`.
`a` must stay below 2^40 and `b` below 2^30 (both always do here).

### Random stream

The rain needs a stream rather than a hash. Each background keeps a counter
`n` that starts at 0. `rand()` returns `hash01(seed, n, 7)` and then adds 1
to `n`. `below(k) = floor(rand() * k)`.

## 3. Digital Rain

Ported from Matrix Editor's `bg.rs`, which ported a web page: 24 steps a
second at speed 1x, each glyph keeping 95% of its brightness per step.

### Glyphs

Half-width katakana, digits with two mirrored look-alikes, and a few
symbols. Every glyph is one cell wide. No Latin letters.

* kana (46): `U+FF66` (ｦ), then `U+FF70` to `U+FF9D` (ｰ, ｱ .. ﾝ) except
  `U+FF9B` (ﾛ), which reads as a box. The small kana `U+FF67` to `U+FF6F`
  are left out too. In order (this is the order of the pick table):
  `ｦｰｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾜﾝ`
* digits (12): `0123456789`, then `Ƨ` (`U+01A7`, a mirrored 2) and `Ɛ`
  (`U+0190`, a mirrored 3). A terminal cannot mirror a glyph, so the
  katakana stay upright.
* symbols (13): `+ - * : = " . < > | ¦ ^ _` (`¦` is `U+00A6`).

A random glyph comes from a **pick table** of 3000 slots, so katakana are
95% of the rain, digits 3⅓% and symbols 1⅔%:

```
slots 0..2849    : kana[i % 46]      for i = 0..2849
slots 2850..2949 : digits[i % 12]    for i = 0..99
slots 2950..2999 : symbols[i % 13]   for i = 0..49
```

`pick = table[below(3000)]`.

### State

* `drops[x]`: the row the next glyph of column `x` lands on (may be
  negative: the drop is still above the screen).
* `cells[y][x]`: empty, or `{ glyph, age, hue }`. `age` counts steps since
  the glyph was drawn (0 = just drawn). `hue` is the Rainbow Rain colour index
  of the stream that drew it.
* `hues[x]`: the current stream colour of column `x` (Rainbow Rain).
* `acc`: fractional steps not yet taken.
* `rained`: seconds of rain so far, starting at 0.

### Resize (also the start: a new rain is a 0 x 0 rain resized)

Cells where old and new sizes overlap are kept; others are empty. Then for
`x = 0 .. cols-1` in order: `drops[x]` keeps its old value if column `x`
existed and that value is below the old `rows`, else becomes the new `rows`
(the column waits for its next stream). `hues[x]` keeps its old value, else
becomes `x % 36`.

### Step

1. Every non-empty cell ages by one. A cell whose age reaches **77** becomes
   empty (`0.95^77 < 0.02 <= 0.95^76`: the editor drops glyphs fainter
   than 2%).
2. For `x = 0 .. cols-1` in order, with `d = drops[x]`:
   * if `0 <= d < rows`: `cells[d][x] = { pick, 0, hues[x] }`;
   * then, if `d >= rows` and `rand() > 0.975`: `drops[x] = entry row` and the column
     takes its next hue (below); otherwise `drops[x] = d + 1`.

   `rand()` is only called when `d >= rows`.

**Entry row**: 0 while `rained < 7.5`, so the rain starts from the top. After
that, with `above = floor(rows / 2)`, it is `below(rows + above) - above`: two
thirds of new streams start at a random row and the rest enter from the top.

**Next hue** for column `x`: starting from `hues[x]`, keep adding 1 (mod 36)
until the value differs from both neighbours' current hues (`hues[x-1]`,
`hues[x+1]`, where they exist). A stream keeps its colour all the way down.

### Advance

```
SPEED_RAIN = 0.10, 0.15, 0.225, 0.30, 0.40, 0.55, 0.70, 0.90, 1.15, 1.55
rained = rained + min(dt, 0.25)
d   = min(dt, 0.25) * SPEED_RAIN[level]
acc = acc + d * 24
n = 0
while acc >= 1 and n < 8: step(); acc = acc - 1; n = n + 1
acc = min(acc, 1)
return n > 0
```

### Paint (base, colour, intensity)

`colour` is a `0xRRGGBB` value or the special value **RAINBOW**
(`0x01000000`). Default colour is `0x00ff00`.

```
s = STRENGTH[intensity]
k = clamp(round(3 / sqrt(max(s, 0.01))), 3, 8)   # fade is shown in steps of k
for each non-empty cell { glyph, age, hue }:
    c = (colour == RAINBOW) ? PALETTE[hue % 36] : colour
    if age == 0: c = mix(c, 0xffffff, 0.5)        # the head of a stream
    a = FADE[floor(age / k) * k] * s
    if a < 0.03: leave the cell empty
    else: cell = { glyph, mix(base, c, a), base }
```

`FADE[n] = 0.95^n`, worked out by repeated multiplication
(`FADE[0] = 1`, `FADE[n] = FADE[n-1] * 0.95`) so every language gets the same
bits.

`PALETTE` is Matrix Editor's 36 rain colours, row by row (4 rows of 9 hues:
grey, red, orange, yellow, green, cyan, blue, purple, pink):

```
ffffff ff9a9a ffc48a fff08a a6ffb0 9af6ff 9abaff d2a6ff ffa6e0
c0c0c0 ff3b3b ff8c1a ffe01a 39ff14 1af0ff 3b7bff a64dff ff4dc4
8a8a8a d62020 d96d00 d4b400 1fbf3a 00b8c4 1f5ad6 7a2fd6 d62f9a
555555 8f1414 914800 8c7700 137a25 00757d 143a8f 4f1d8f 8f1f66
```

## 4. The line rule

With a background on, the background shows around the text, not under it:

* Spaces and tabs **before the first** and **after the last** visible
  character of a line show the background.
* **Three cells** of the theme's solid background sit just before the first
  and just after the last character (a margin, so the animation never
  touches a letter). The leading margin is cut off at column 0.
* Everything **between** the first and last character, spaces included,
  is the theme's solid background (with the editor's own text on it).
* A **blank** line (empty or only spaces and tabs) is all background.
* Line 1 is no different: rain falls on the first row too.
* Rows past the end of the file are blank lines.

In display columns of the line (tabs expanded):

```
first = display column of the first character that is not ' ' or '\t'
end   = display column just after the last such character
solid = [max(first - 3, 0), end + 3)        # empty for a blank line
```

Screen column `x` of a row scrolled sideways by `scroll` shows the
background when `x + scroll` is outside `solid`.

Display width: a tab moves to the next multiple of the tab width (the
editor uses 4). The helper `line_span` counts every other code point as 1
cell, except East Asian wide ranges (2 cells): `U+1100-115F`,
`U+2E80-303E`, `U+3041-33FF`, `U+3400-4DBF`, `U+4E00-9FFF`,
`U+A000-A4CF`, `U+AC00-D7A3`, `U+F900-FAFF`, `U+FE30-FE4F`,
`U+FF00-FF60`, `U+FFE0-FFE6`, `U+1F300-1F64F`, `U+1F900-1F9FF`,
`U+20000-3FFFD`. Editors that know their own widths (most do) should pass
their own `first` and `end` to `solid_span` instead.

Selections and search highlights keep their own colour wherever they are:
that is the editor's business, not the background's.

Optional (Matrix Editor does this): the rain may fall through the
line-number gutter, with one clear cell either side of each number.

## 5. Differences from the editor

The ports keep every rule above. These differ, on purpose:

* **Random numbers.** The editor seeds `xorshift64*` and a 64-bit
  SplitMix-style hash from the clock. The ports use `hash01` above so Lua
  (doubles only, no bit operations) gets the same numbers as C and Rust.
  Same seed, same frame, in every language; but not the editor's frames.
* **Precision.** The editor uses 32-bit floats; the ports use doubles.
* **Rain age.** The editor stores a brightness that is multiplied by 0.95
  each step and recovers the age with a logarithm. The ports store the age
  as an integer, which is what that brightness encodes.

## 6. Golden frames

`shared/cases.txt` lists test cases; `shared/golden/<case>.txt` holds the
frames every port must produce. A case is a block of `key value` lines:

```
case <name>
kind rain
size <cols> <rows>
seed <n>
intensity <1-10>
speed <1-10>
color <rrggbb> | rainbow
base <rrggbb>
tab <n>
snap <frame> [<frame> ...]        frames after which to dump, ascending
lines
<text lines, verbatim, one per row; tabs are real tabs>
end
```

Each frame is `advance(1/24, speed)` then (at a snap) `paint`, and the
line rule is applied to the text lines (rows without a line are blank).

The golden file is:

```
case <name>
frame <n>
<one line per row: cells separated by single spaces>
...
```

A cell is `T` where the line rule leaves it to the editor's text and
theme background, otherwise `<codepoint hex, upper case, at least 4
digits>/<fg rrggbb>/<bg rrggbb>`, e.g. `FF71/1f7a1f/101c14` or
`0020/101c14/101c14`. Each port's test writes this text and compares it
byte for byte with the golden file. The C test can rewrite the goldens
(`make golden`) when the spec changes on purpose.

Results depend on the platform's `sin`, `exp`, `pow` and `sqrt` only in
the last bit, which would have to land exactly on a rounding boundary to
change a cell. The goldens were made and checked on macOS (arm64).

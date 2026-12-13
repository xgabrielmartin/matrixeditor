# Digital Rain: the Lua port

Pure Lua 5.1: no bit operations, no `utf8` library, no C modules, so it runs on Lua 5.1-5.4, LuaJIT (Neovim) and gopher-lua (micro) alike. One file: `bgcore.lua`.

```lua
local bg = require("bgcore")
local rain = bg.Rain.new(seed)
local frame = bg.new_frame()
rain:resize(cols, rows)
if rain:advance(dt, speed) then rain:paint(theme_bg, bg.RAIN_DEFAULT, intensity, frame) end
-- frame.ch[i], frame.fg[i], frame.bg[i] with i = y * cols + x + 1
```

The comment at the top of the core says what your editor must provide and
how one frame goes; `../SPEC.md` has the exact rules.

## Test

`lua test_golden.lua ..` (or `luajit`, or `nvim --headless --clean -l test_golden.lua ..`).

## Examples

See `examples/`: each folder has a README that says how far that editor's
API lets the background go and whether the example was built and run.

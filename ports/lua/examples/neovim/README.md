# Neovim: the Digital Rain background, as a plugin

**Status: run in Neovim** (0.12, in a real terminal): the background draws
around the text, on blank lines and on the rows past the end of the buffer.

Neovim has no layer behind its text, but its API can paint around it:

* Buffer lines: a decoration provider adds overlay extmarks at fixed window
  columns (`virt_text_win_col`) for the blank part before a line's text and
  everything after it. They are ephemeral, so nothing piles up.
* Rows past the end of the buffer: a borderless, unfocusable float at the
  lowest z-index covers them.
* A libuv timer advances the core 24 times a second and asks for a redraw
  only when something moved.

The core is `lua/digital_rain/bgcore.lua`, a link to `../../../../bgcore.lua`
(copy the file in its place if you move the plugin).

Step-by-step install, with the tools for each system: [INSTALL.md](../../../INSTALL.md#neovim).

## Install

Add this folder to `runtimepath` (any plugin manager can point at a local
folder):

```lua
vim.opt.rtp:prepend("/path/to/matrixeditor/ports/lua/examples/neovim")
```

Needs `termguicolors`.

`:Backdrop` toggles, `:Backdrop 9f3044` sets the colour, `:Backdrop
rainbow` gives Rainbow Rain, `:Backdrop off`, `:Backdrop intensity 6`,
`:Backdrop speed 5`. Or from Lua:

```lua
require("digital_rain").setup({ color = 0x9f3044, intensity = 8 })
require("digital_rain").start()
```

## Limits

* The current window only.
* With `wrap` on, a wrapped line's extra screen rows get no background.
* Folds count as single lines.

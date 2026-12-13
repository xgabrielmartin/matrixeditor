# Vim (terminal): the Digital Rain background, as a patch

**Status: built and run.** Applied to Vim `76a14c7` (3 Dec 2026), built with
`--with-features=huge`, and checked in a terminal: the rain draws around
the text, in split windows and on the `~` rows.

Terminal Vim has no layer behind its text, and its script API can't paint
arbitrary cells past the end of a line or on the `~` rows, so this is a small
patch to Vim's C source.

## What it does

`backdrop.c` runs at the end of every `update_screen()`. It paints the
background into the cells the line rule leaves free: the blank part before a
line's first character, everything after its last (3 cells of theme
background kept on each side), blank lines, and the `~` rows. It only paints
a cell that Vim left blank with the default colours (or EndOfBuffer's on the
`~` rows), or one it painted itself before. So the cursor line, Visual
selection, `'list'` characters, `'colorcolumn'` and popups keep their own
look. `screen_puts_len()` compares with what is already on screen, so only
the cells that changed are sent to the terminal.

The whole screen is one layer, so the rain runs on across split
windows. Widths come from Vim itself (`win_linetabsize`: tabs, wide
characters, `'vartabstop'`).

## Install

Step by step, with the tools to install on each system: see
[INSTALL.md](../../../INSTALL.md#vim). In short, from a Vim checkout:

```sh
sh /path/to/matrixeditor/ports/c/examples/vim/apply.sh /path/to/vim
cd /path/to/vim && ./configure --with-features=huge && make
```

`apply.sh` copies `backdrop.c` and the C core into `src/` and applies
`vim.patch`.
`vim.patch` touches two files: it adds the two objects to `src/Makefile` and
one call (`backdrop_draw()`) to `src/drawscreen.c`.

Then in your vimrc (or `:source` it):

```vim
source /path/to/matrixeditor/ports/c/examples/vim/backdrop.vim
```

`:Backdrop` toggles, `:Backdrop 9f3044` sets the colour, `:Backdrop
rainbow` gives Rainbow Rain, `:Backdrop off`. Settings are `g:backdrop`
(`'on'`/`'off'`), `g:backdrop_color` (`'rrggbb'` or `'rainbow'`),
`g:backdrop_intensity`, `g:backdrop_speed` (1-10). `backdrop.vim` starts a 24 fps timer that runs `:redraw`.

## Limits

* Needs `'termguicolors'` (24-bit colour).
* Vim keeps every colour pair it ever sees (at most 65535); the rain uses
  a few dozen.
* With `'wrap'`, only the first screen row of a wrapped line gets the
  background.
* The GUI (gvim, MacVim) draws differently and is not covered.

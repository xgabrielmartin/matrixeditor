# Digital Rain for Emacs (pure Emacs Lisp)

The Digital Rain and Rainbow Rain background for GNU Emacs, drawn around
your text. No modules, no compiler, no packages from ELPA.

| File | What |
| --- | --- |
| `digital-rain-core.el` | the core: computes frames, draws nothing |
| `digital-rain.el` | the minor mode that draws the rain in the selected window |
| `test-golden.el` | checks the core against `../shared/golden/` |

The top of each file says what it needs to work in Emacs.

Step-by-step install, with the tools for each system: [INSTALL.md](../INSTALL.md#emacs).

## Turn it on

```elisp
(add-to-list 'load-path "/path/to/matrixeditor/ports/elisp")
(require 'digital-rain)
(setq digital-rain-color #x00ff00)    ; any #xRRGGBB, or 'rainbow
(digital-rain-mode 1)                 ; M-x digital-rain-mode toggles it
```

Settings: `digital-rain-color`, `digital-rain-intensity` (1..10),
`digital-rain-speed` (1..10), `digital-rain-fps` (24). Byte-compile the
two files (`M-x byte-compile-file`, or
`emacs --batch -Q -L . -f batch-byte-compile *.el`): run from source they
are several times slower and make far more garbage.

## Test

```bash
emacs --batch -Q -l test-golden.el
```

All 5 checks (4 rain cases and the hash) pass on Emacs 31.1, macOS.

## How it was tried

Emacs 31.1 on macOS (Apple silicon), `tango-dark` theme, a short C file.

| Where | Window | CPU (one core) |
| --- | --- | --- |
| terminal, `emacs -nw`, truecolor | 80 x 24 | about 3-7% (speed 3), 27% (speed 10) |
| Emacs app | 100 x 32 | about 25% (speed 3), 45% (speed 10) |
| either | | 0% when the mode is off |

The core is cheap (about 3 ms a frame for 120 x 45, byte-compiled); most of
the time goes to Emacs redrawing the screen. The mode measures how long each
frame took and waits at least that long before the next, and it skips
frames while keys are waiting, so typing never lags; on a slow display it
shows fewer frames a second instead of freezing.

In the app, the katakana come from a fallback font (Hiragino on macOS)
that is a pixel narrower than Menlo's columns. Left alone, each row of rain
drifted sideways by a different amount as its glyphs changed, so the rain
wobbled. The mode measures every rain glyph once per font and gives a
narrow one a thin pad (a wide one would be swapped for `.`), so every cell
sits exactly on its column. That costs some speed in the app: at speed 10
it draws about half as many frames a second. At the default speed 3 there
is no difference. In a terminal nothing changes.

## Known limits

* The selected window only.
* A wrapped line wider than the window gets rain only at its start; with
  `truncate-lines` it gets none after the text.
* Trailing spaces and tabs show as rain, as the line rule says.
* Variable-pitch fonts and text scaling (C-x C-+) break the columns.

# Digital Rain background ports

Standalone ports of the Digital Rain background (falling glyphs with a bright head and a fading tail, in any colour, or Rainbow Rain), from Matrix Editor (`me`), for other text editors
to use. Matrix Editor itself does not use this code: nothing
here is part of its build or its binary.

Each port is a small core with no dependencies beyond its language's
standard library. It never draws: it takes the screen size, the time and the
theme background, and fills one cell (glyph, foreground, background) per
screen position. The editor draws those cells around its own text, using the
line rule (`line_span`): background before a line's first character and
after its last, with 3 cells of plain theme background kept either side;
blank lines are all background.

The top of every core file says what an editor has to provide (cell
drawing, the theme background, a timer, the visible lines) and how one
frame goes.

## Install

**[INSTALL.md](INSTALL.md)** has step-by-step instructions for each editor
(Emacs, Neovim, Vim, Helix, Orbiton, micro, Kakoune, GNU nano, Tilde and
VS Code, also VSCodium and Cursor), with the tools to install on macOS and
Linux.

## Layout

| Folder | What | Tested |
| --- | --- | --- |
| `SPEC.md` | the exact rules every port follows | |
| `shared/` | test cases and golden frames | |
| `c/` | C99 core, golden test, terminal demo | yes |
| `c/examples/vim` | Vim patch | built and run |
| `c/examples/nano` | GNU nano patch | built and run |
| `cpp/` | header-only C++17 core, golden test | yes |
| `cpp/examples/kakoune` | Kakoune patch | built and run |
| `cpp/examples/tilde` | patch to libt3widget, and a build script for Tilde | built and run |
| `lua/` | pure Lua 5.1 core (also LuaJIT, 5.2-5.4), golden test | yes |
| `lua/examples/neovim` | Neovim plugin | run in Neovim |
| `elisp/` | pure Emacs Lisp core, golden test, and an Emacs minor mode | yes, run in Emacs 31.1 (terminal and app) |
| `rust/` | Rust core crate, golden test | yes |
| `rust/examples/helix` | Helix patch | built and run |
| `go/bgcore` | Go core, golden test | yes (Go 1.27.4) |
| `go/examples/orbiton` | Orbiton patch and apply script | built and run |
| `go/examples/micro` | micro patch | built and run |
| `js/` | plain JavaScript core, golden test | yes |
| `js/examples/vscode` | VS Code extension (also VSCodium, Cursor) | run in VS Code on macOS and Linux |

`lua/examples/micro` explains why micro needs the Go patch instead.

## The characters

71 in all, each one terminal cell wide (the full rule is in `SPEC.md`):

* katakana (46): `ｦｰｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾜﾝ` (no ﾛ: it reads as a box)
* digits (12): `0123456789ƧƐ`
* symbols (13): `+ - * : = " . < > | ¦ ^ _`

## Run the tests

Every core must reproduce the frames in `shared/golden/` exactly (4 Digital Rain cases
plus a check of the hash function):

```bash
cd c && make test
```

```bash
cd cpp && make test
```

```bash
cd lua && lua test_golden.lua ..
```

```bash
cd elisp && emacs --batch -Q -l test-golden.el
```

```bash
cd rust && cargo test
```

```bash
cd go/bgcore && go test ./...
```

```bash
cd js && node test_golden.js ..
```

The C demo shows the background in a plain truecolor terminal: `cd c &&
make demo && ./demo rainbow`.

## License

MIT, see `LICENSE`.

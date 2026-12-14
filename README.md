<h1 align="center">Matrix Editor</h1>

![Matrix Editor with digital rain behind it](digitalrain.gif)

![Matrix Editor with Rainbow Rain behind it](rainbowrain.gif)

<p align="center"><em>Rainbow Rain: every stream keeps its own colour.</em></p>

A mature intuitive terminal text editor built with [rust](https://rustup.rs/) + [ratatui](https://ratatui.rs/) that aims to be somewhere between nano and vim, full mouse support, menus, a digital rain background and 900 themes.
Everything works with the mouse or the keyboard alone.

- **Menu bar** (File, Edit, View, Theme, Background, About) with drop-down menus that
  light up under the pointer; click, or press-drag-release, or F2 and arrows
- **Full mouse support:** click to place the cursor, drag to select,
  double-click a word, triple-click a line, click or drag line numbers to pick
  whole lines, wheel to scroll (Shift+wheel scrolls sideways)
- **Scrollbar** you can click and drag
- **Syntax highlighting** for 200+ languages (syntect plus two-face), picked from the file name
- **Themes:** all 900+ iTerm2-Color-Schemes built in, with live preview (Ctrl+T).
  Syntax is coloured by ten categories (keywords, commands, types, attributes,
  variables, values, numbers, strings, characters, comments) taken from each
  theme's palette, so every terminal theme gives matching code colours
- **Theme editor:** change any category or the base colours, then save the
  result as your own theme (kept in `~/.config/matrixeditor/themes/`); rename or delete
  your own themes from the Theme menu
- **File browser** for File › Open: Icon, List (click a column to sort) and
  Column views: one click goes into a folder, a double-click opens a file;
  a clickable path bar, a filter box, hidden files on or off;
  pick the default under View › File View
- **Cursor:** a line by default, or a block or underscore (View › Cursor), with
  an adjustable blink speed
- **Line numbers,** undo and redo, cut, copy, paste (system clipboard), find,
  go to line, indent and outdent
- **Digital rain background,** drawn faintly behind the text: green
  katakana, digits and symbols falling in columns with a fading trail, with
  live **intensity** and **speed** controls, a choice of 36 **colours** (or
  Default green) under Background › Rain Color,
  capped at 24 frames a second, and only changed cells are sent to the terminal

## Platforms

macOS, Linux, the BSDs and Windows. Matrix Editor works out where it is when it's
built and uses the right place for each:

| | Settings and themes | Clipboard |
| --- | --- | --- |
| macOS, Linux, BSD | `~/.config/matrixeditor/` (or `$XDG_CONFIG_HOME/matrixeditor/`) | the system clipboard (X11 or Wayland on Linux/BSD) |
| Windows | `%APPDATA%\matrixeditor\` | the Windows clipboard |

If the system clipboard can't be reached (over SSH, or with no display),
matrixeditor falls back to `pbcopy`/`wl-copy`/`xclip`/`xsel`/`clip.exe` and, for
copying, to OSC 52, which asks the terminal to set the clipboard. Use a
modern terminal: Windows Terminal on Windows.

## Install

Needs [Rust](https://rustup.rs) 1.90 or newer.

On Linux, install Rust with rustup (`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`) and a C linker (`build-essential` on Debian/Ubuntu, `gcc` on Fedora, `base-devel` on Arch). No X11 or Wayland development packages are needed for the clipboard. From a clone of this repo, run `cargo install --path . --locked`; the binary lands in `~/.cargo/bin`.

```sh
cargo install matrix-editor --locked # from crates.io
cargo install --path . --locked     # or from a clone of this repo
me                                  # an empty file
me file.py                          # open (or start) a file
```

### WezTerm

WezTerm doesn't find a font for the rain's half-width katakana on its own
and draws boxes instead. The first time `me` runs inside WezTerm (and only
there), it writes `~/.wezterm.lua` with a font that has them as a fallback
(Hiragino Sans on macOS, Yu Gothic on Windows, Noto Sans CJK JP on Linux and
the BSDs); restart WezTerm once. If you already have a WezTerm config, `me`
leaves it alone and says so once; add the font yourself:

```lua
config.font = wezterm.font_with_fallback({ 'JetBrains Mono', 'Hiragino Sans' })
```

### Homebrew (tap sketch)

Make a tap repo called `homebrew-tap` with `Formula/matrixeditor.rb`:

```ruby
class Matrixeditor < Formula
  desc "Matrix Editor: terminal text editor with menus, mouse support and themes"
  homepage "https://github.com/xgabrielmartin/matrixeditor"
  url "https://github.com/xgabrielmartin/matrixeditor/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "<sha256 of that tarball>"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/me --version")
  end
end
```

Then `brew install xgabrielmartin/tap/matrixeditor`; the command is `me`. Get the checksum with
`curl -sL <url> | shasum -a 256` after tagging the release.

## Getting started

Run `me` in a terminal for an empty file, or `me notes.txt` to open a file (or start a new one).

- Type to write; move with the arrow keys or the mouse.
- Ctrl+S saves, Ctrl+O opens another file, Ctrl+Q quits (it asks first if there are unsaved changes).
- Click the menu bar at the top, or press F2, to reach everything else.
- Ctrl+T picks a theme. F5 turns the digital rain on or off, F6 and F7 make it fainter or brighter, and Background › Rain Color picks its colour.
- F1 shows every key and mouse action inside the editor; the full list is under [Keys](#keys) below.

## Use the Digital Rain background in your editor

The Digital Rain background is also ported to other editors. Each port is written in the language its editor is written in or scripted with, so it fits in natively, with no dependencies beyond that language's standard library.

| Editor | Port language |
| --- | --- |
| [Emacs](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#emacs) | Emacs Lisp |
| [Neovim](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#neovim) | Lua |
| [Vim](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#vim) | C |
| [Helix](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#helix) | Rust |
| [Orbiton](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#orbiton) | Go |
| [micro](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#micro) | Go |
| [Kakoune](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#kakoune) | C++ |
| [GNU nano](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#gnu-nano) | C |
| [Tilde](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#tilde) | C++ |
| [VS Code, VSCodium, Cursor](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md#vs-code-also-vscodium-and-cursor) | JavaScript |

Get the files and point `$PORTS` at them, then follow your editor's steps in [ports/INSTALL.md](https://github.com/xgabrielmartin/matrixeditor/blob/main/ports/INSTALL.md):

```bash
git clone https://github.com/xgabrielmartin/matrixeditor.git ~/matrixeditor
export PORTS="$HOME/matrixeditor/ports"
```

## Keys

| Keys | Does |
| --- | --- |
| Ctrl+O, Ctrl+S | open, save |
| Ctrl+Shift+N | new file (plain Ctrl+N is next page) |
| F12 (or Ctrl+Shift+S) | save as |
| Ctrl+Z, Ctrl+R (or Ctrl+Y, Ctrl+Shift+Z) | undo, redo |
| Ctrl+K | cut the line; press again to add the next line to the cut |
| Ctrl+U | uncut: paste what Ctrl+K cut |
| Ctrl+B, Ctrl+N | previous page, next page (PgUp/PgDn too) |
| Ctrl+X, Ctrl+C, Ctrl+V | cut, copy, paste (the whole line when nothing is selected) |
| Ctrl+A | select all |
| Ctrl+F, then Enter / ↑ ↓ | find, next, previous (Alt+C or the Aa button: match case) |
| F3, Shift+F3 | find next, previous |
| Ctrl+H | replace: Tab switches between Find and Replace, Enter replaces one, Alt+Enter (or the All button) replaces all |
| Ctrl+G | go to line |
| Shift+arrows, Shift+Home/End | select |
| Ctrl or Alt + ←/→ | move by word |
| Ctrl+Home, Ctrl+End | start, end of file |
| Tab, Shift+Tab | indent, outdent (whole lines when several are selected) |
| F2 | open the menus from the keyboard |
| F4 | WASD mode: W A S D move, Q E jump a word, Shift selects, letters don't type; Esc (or F4) leaves |
| F10, F11 | cursor blinks slower, faster |
| Ctrl+T | choose a theme: type to filter, ↑↓ previews, Enter keeps, Esc puts the old one back |
| F5 | digital rain on or off |
| F6, F7 | background fainter, brighter |
| F8, F9 | background slower, faster |
| F1 | keys and mouse help |
| Ctrl+L | redraw the whole screen |
| Ctrl+Q | quit (asks about unsaved changes) |


## Enable Opacity

By default Matrix Editor paints the theme's background colour. Turn on
View › Enable Opacity to draw on your terminal's own background instead, so Ghostty or
iTerm2 opacity and blur show through; the rain is drawn as glyphs only.

Enable Opacity on Linux is in beta.

## Settings

Background, intensity, speed, rain colour, line numbers and soft wrap (View ›
Soft Wrap, off by default) are remembered in
`~/.config/matrixeditor/settings` (a plain `key=value` file). Where the cursor was
in each file is kept in `~/.config/matrixeditor/places` (the last 300 files), so a
file reopens where you left it.

## Language

Menus, messages and help follow the system language: on macOS the first of
your preferred languages, on Windows your display language, and on Linux and
the BSDs `LC_ALL`, `LC_MESSAGES`, `LANGUAGE` or `LANG`. To pick one yourself, put
`language=de` (or `ja`, `pt-BR`, `zh-Hant`, …) in the settings file;
`language=auto` goes back to the system's. English is used for anything else.
Included: Arabic, Basque, Bengali, Bulgarian, Catalan, Chinese (Simplified,
Traditional, Hong Kong), Croatian, Czech, Danish, Dutch, English (US, UK),
Estonian, Finnish, French (France, Canada), Galician, German, Greek, Hebrew,
Hindi, Hungarian, Indonesian, Italian, Japanese, Korean, Latvian, Lithuanian,
Malay, Norwegian Bokmål, Persian, Polish, Portuguese (Brazil, Portugal),
Romanian, Russian, Serbian (Cyrillic, Latin), Slovak, Slovenian, Spanish
(Spain, Latin America), Swedish, Thai, Turkish, Ukrainian and Vietnamese. Each
is one file in `src/lang/`.

Text in any script can be typed and edited: accented letters, Indic and Thai
syllables, emoji sequences and flags move and delete as one character, and wide
CJK characters take two cells. Right-to-left text is kept in logical order;
showing it right to left is up to the terminal.

Saves write a temporary file next to the original and rename it into place,
so a failed save never leaves a half-written file; permissions are kept.

## Notes

- Mouse hover needs a terminal that reports pointer motion (any-event
  tracking): iTerm2, Terminal.app, Ghostty, kitty, WezTerm, Alacritty and
  Windows Terminal all do.
- The rain is made of these characters and nothing else:
  - 46 half-width katakana: ｦｰｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾜﾝ
  - the digits 0123456789, plus Ƨ and Ɛ standing in for a mirrored 2 and 3
  - 13 keyboard symbols: + - * : = " . < > | ¦ ^ _

  A terminal can't draw characters mirrored or upside down, so the
  katakana are upright. ﾛ is left out because it reads as a box.
- Tabs show as 4 columns; the Tab key inserts spaces. Line endings (LF or
  CRLF) and a missing final newline are kept as they were.

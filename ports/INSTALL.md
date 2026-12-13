# Installing the Digital Rain background

Step by step, for each editor: getting the files, building or loading,
turning the rain on, and changing its colour and settings. Everything here
works for Rainbow Rain too: it is a colour setting.

| Editor | How it goes in | Tested |
| --- | --- | --- |
| [Emacs](#emacs) | a package of two `.el` files, no compiling | macOS (app and terminal), Linux (app and terminal) |
| [Neovim](#neovim) | a Lua plugin | macOS, Linux |
| [Vim](#vim) | a small patch, then build Vim | macOS, Linux |
| [Helix](#helix) | a small patch, then build Helix | macOS |
| [Orbiton](#orbiton) | a small patch, then build Orbiton | macOS, Linux |
| [micro](#micro) | a small patch, then build micro | macOS, Linux |
| [Kakoune](#kakoune) | a small patch, then build Kakoune | macOS, Linux |
| [GNU nano](#gnu-nano) | a small patch, then build nano (256 colours) | macOS, Linux |
| [tilde](#tilde) | a patch to its drawing library, then build Tilde (256 colours) | macOS, Linux |
| [VS Code](#vs-code-also-vscodium-and-cursor) | an extension (it changes VS Code's own files, see its section) | macOS, Linux |

"Tested" means the steps on this page were followed as written, on fresh
copies, in December 2026. BSD and Windows are untested for every editor:
where they differ, the notes say what should change.

## Before you start

### 1. Get the files

Clone or download the repository that holds this `ports` folder and keep
it somewhere permanent: Emacs, Neovim, Vim and Helix load the rain from it
while they run. Every command below calls that folder `$PORTS`, so set it
once in the terminal you work in (use your own path):

```bash
export PORTS="$HOME/matrixeditor/ports"
```

On Windows, in PowerShell:

```powershell
$env:PORTS = "$HOME\matrixeditor\ports"
```

Check it points at the right place: `ls "$PORTS"` should list `c`, `elisp`,
`go`, `lua` and `rust`.

### 2. Use a terminal with 24-bit colour and a font with katakana

The fading trails need 24-bit ("truecolor") colour. kitty, WezTerm, Ghostty,
iTerm2, Alacritty, GNOME Terminal, Konsole and Windows Terminal all have
it. Check with:

```bash
echo $COLORTERM
```

It should print `truecolor` or `24bit`. If it prints nothing but your
terminal does have 24-bit colour, add `export COLORTERM=truecolor` to your
shell's startup file (`~/.zshrc` or `~/.bashrc`). Inside tmux, also add
`set -as terminal-features ",*:RGB"` to `~/.tmux.conf`.

The rain is mostly half-width katakana. macOS has them built in; on Linux
install a CJK font if they show as boxes (`sudo apt install fonts-noto-cjk`,
`sudo dnf install google-noto-sans-cjk-fonts`,
`sudo pacman -S noto-fonts-cjk`).

## Emacs

Works in the Emacs app and in `emacs -nw`. Pure Emacs Lisp: nothing to
build, nothing from ELPA.

**You need** Emacs 27.1 or newer; 29.1 or newer in the app (older versions
cannot keep the columns exactly straight there). Tested on Emacs 31.1
(macOS) and 30.1 (Debian 13).

| System | Install Emacs |
| --- | --- |
| macOS | `brew install --cask emacs` (the app) or `brew install emacs` (terminal) |
| Debian, Ubuntu | `sudo apt install emacs` |
| Fedora | `sudo dnf install emacs` |
| Arch | `sudo pacman -S emacs` |
| FreeBSD (untested) | `sudo pkg install emacs` |
| Windows (untested) | `winget install GNU.Emacs` |

**Steps**

1. Byte-compile the two files once (they run several times faster that
   way). Do it again whenever you update them:

   ```bash
   cd "$PORTS/elisp" && emacs --batch -Q -L . -f batch-byte-compile digital-rain-core.el digital-rain.el
   ```

2. Open your init file (`~/.emacs.d/init.el`, `~/.config/emacs/init.el`
   or `~/.emacs`, whichever you use) and add these lines. Emacs does not
   read `$PORTS`, so write the folder out in full:

   ```elisp
   (add-to-list 'load-path "~/matrixeditor/ports/elisp")
   (require 'digital-rain)
   (setq digital-rain-color #x00ff00)    ; any #xRRGGBB, or 'rainbow
   (digital-rain-mode 1)
   ```

3. Restart Emacs. The rain falls in the selected window.

**Turn it on and off:** `M-x digital-rain-mode`.

**Settings** (in the init file, before the mode line, or with
`M-x customize-group RET digital-rain`):

| Setting | Values |
| --- | --- |
| `digital-rain-color` | `#xRRGGBB` (default `#x00ff00`, green), or `'rainbow` for Rainbow Rain |
| `digital-rain-intensity` | brightness, 1..10, default 10 |
| `digital-rain-speed` | 1..10, default 3 |
| `digital-rain-fps` | frames a second, default 24 |

To change a setting while it runs, set it and toggle the mode off and on.

**In a terminal:** if the trails look banded, start Emacs with
`COLORTERM=truecolor emacs -nw`.

**Remove it:** delete the lines from your init file.

## Neovim

A Lua plugin: nothing to build.

**You need** Neovim 0.10 or newer, and `termguicolors`. Tested on Neovim
0.12 (macOS) and 0.10.4 (Debian 13).

| System | Install Neovim |
| --- | --- |
| macOS | `brew install neovim` |
| Debian 13, Ubuntu 25.04 and newer | `sudo apt install neovim` |
| Ubuntu 24.04 and older | its package is too old (0.9): use the release from github.com/neovim/neovim/releases |
| Fedora | `sudo dnf install neovim` |
| Arch | `sudo pacman -S neovim` |
| FreeBSD (untested) | `sudo pkg install neovim` |
| Windows (untested) | `winget install Neovim.Neovim` (see the note below) |

**Steps**

1. Open `~/.config/nvim/init.lua` (on Windows
   `~\AppData\Local\nvim\init.lua`) and add, with your own path:

   ```lua
   vim.opt.termguicolors = true
   vim.opt.rtp:prepend(vim.fn.expand("~/matrixeditor/ports/lua/examples/neovim"))
   require("digital_rain").setup({ color = 0x00ff00 })
   require("digital_rain").start()
   ```

2. Restart Neovim. Leave out the `start()` line if you would rather turn
   it on by hand.

**Turn it on and off:** `:Backdrop` toggles, `:Backdrop on`, `:Backdrop off`.

**Settings:** `:Backdrop 9f3044` sets the colour, `:Backdrop rainbow` gives
Rainbow Rain, `:Backdrop intensity 6`, `:Backdrop speed 5`. In `init.lua`,
pass them to `setup`:

| Setting | Values |
| --- | --- |
| `color` | `0xRRGGBB`, default `0x00ff00`; for Rainbow Rain, `require("digital_rain.bgcore").RAIN_RAINBOW` |
| `intensity` | 1..10, default 10 |
| `speed` | 1..10, default 3 |
| `fps` | default 24 |

**If you move the plugin folder** out of `ports/`: copy `$PORTS/lua/bgcore.lua`
over `lua/digital_rain/bgcore.lua` inside it (in `ports/` that file is a
link to the shared core). Do the same on Windows, where git may not check
links out.

**Remove it:** delete the lines from `init.lua`.

## Vim

Terminal Vim has no way for a script to paint where the rain goes, so this
is a small patch to Vim's C source and a Vim built from it.

**You need** git, a C compiler, make and the ncurses headers:

| System | Install the tools |
| --- | --- |
| macOS | `xcode-select --install` |
| Debian, Ubuntu | `sudo apt install git build-essential libncurses-dev` |
| Fedora | `sudo dnf install git gcc make ncurses-devel` |
| Arch | `sudo pacman -S --needed git base-devel ncurses` |
| FreeBSD (untested) | `sudo pkg install git gmake`, and type `gmake` where it says `make` |
| Windows | use WSL and follow the Debian, Ubuntu steps; native Windows Vim is not covered |

**Steps**

1. Get Vim's source. The patch was made on commit `76a14c7`; newer
   commits usually work too, and if the patch does not apply, check out
   that one:

   ```bash
   git clone https://github.com/vim/vim.git ~/src/vim-rain
   ```

   ```bash
   cd ~/src/vim-rain && git checkout 76a14c7
   ```

2. Add the patch:

   ```bash
   sh "$PORTS/c/examples/vim/apply.sh" ~/src/vim-rain
   ```

3. Build it and install it into `~/.local` (no `sudo`, and the system Vim
   stays as it is):

   ```bash
   cd ~/src/vim-rain && ./configure --with-features=huge --prefix="$HOME/.local" && make && make install
   ```

4. Make sure `~/.local/bin` comes first in your `PATH`
   (`export PATH="$HOME/.local/bin:$PATH"` in `~/.zshrc` or `~/.bashrc`),
   then check `which vim` prints `~/.local/bin/vim`.

5. Add to `~/.vimrc`, with your own path:

   ```vim
   let g:backdrop_color = '00ff00'
   source ~/matrixeditor/ports/c/examples/vim/backdrop.vim
   ```

6. Start `vim`.

**Turn it on and off:** `:Backdrop` toggles, `:Backdrop off`.

**Settings:** `:Backdrop 9f3044` sets the colour, `:Backdrop rainbow` gives
Rainbow Rain. In `~/.vimrc`, before the `source` line:

| Setting | Values |
| --- | --- |
| `g:backdrop` | `'on'` or `'off'`, default on |
| `g:backdrop_color` | `'rrggbb'`, default `'00ff00'`, or `'rainbow'` |
| `g:backdrop_intensity` | 1..10, default 10 |
| `g:backdrop_speed` | 1..10, default 3 |

`backdrop.vim` turns on `termguicolors`.

**Remove it:** `cd ~/src/vim-rain && make uninstall`, and delete the
lines from `~/.vimrc`.

## Helix

Helix has no plugins yet, so this is a small patch to Helix's source and a
Helix built from it.

**You need** git, a C compiler (Helix builds its syntax grammars with it)
and Rust from rustup.rs. Helix picks its own Rust version on the first
build.

| System | Install the tools |
| --- | --- |
| macOS | `xcode-select --install`, then Rust from https://rustup.rs |
| Debian, Ubuntu | `sudo apt install git build-essential`, then Rust from https://rustup.rs |
| Fedora | `sudo dnf install git gcc gcc-c++ make`, then Rust from https://rustup.rs |
| Arch | `sudo pacman -S --needed git base-devel rustup && rustup default stable` |
| FreeBSD, Windows (untested) | git, a C compiler and rustup; the steps are the same |

**Steps**

1. Get Helix's source. The patch was made on commit `ffcec2e`:

   ```bash
   git clone https://github.com/helix-editor/helix.git ~/src/helix-rain
   ```

   ```bash
   cd ~/src/helix-rain && git checkout ffcec2e
   ```

2. Add the patch (it also points Helix at `$PORTS/rust` for the core):

   ```bash
   sh "$PORTS/rust/examples/helix/apply.sh" ~/src/helix-rain
   ```

3. Build and install it. This takes several minutes, and puts `hx` in
   `~/.cargo/bin`, replacing a Helix you installed with cargo before:

   ```bash
   cd ~/src/helix-rain && cargo install --path helix-term --locked
   ```

4. Show Helix where its themes and grammars are: the `runtime` folder of
   the checkout (keep the checkout). If you already have a
   `~/.config/helix/runtime` folder from another Helix, move it aside first.

   ```bash
   mkdir -p ~/.config/helix && ln -sfn ~/src/helix-rain/runtime ~/.config/helix/runtime
   ```

   Check with `hx --health`: the line "Runtime directory does not exist"
   must not name `~/.config/helix/runtime`. On Windows, set the
   `HELIX_RUNTIME` environment variable to that `runtime` folder instead.

**Turn it on:** it is off unless `DIGITAL_RAIN` is set, so the patched
Helix behaves like any other until you ask:

```bash
DIGITAL_RAIN=on hx file.c
```

```bash
DIGITAL_RAIN=rainbow hx file.c
```

To have it every time, add `export DIGITAL_RAIN=on` to `~/.zshrc` or
`~/.bashrc`.

**Settings** (environment variables, read when Helix starts):

| Variable | Values |
| --- | --- |
| `DIGITAL_RAIN` | `on` (green), a colour as `RRGGBB` (e.g. `9f3044`), or `rainbow`; unset means off |
| `DIGITAL_RAIN_INTENSITY` | 1..10, default 10 |
| `DIGITAL_RAIN_SPEED` | 1..10, default 3 |

With a theme that sets no `ui.background` (the default theme), the rain is
drawn see-through, over your terminal's background.

**Remove it:** `cargo uninstall helix-term`, and `rm ~/.config/helix/runtime`.

## Orbiton

A small patch to Orbiton's source and an Orbiton built from it.

**You need** git and Go 1.26 or newer.

| System | Install the tools |
| --- | --- |
| macOS | `brew install go` |
| Debian, Ubuntu, Fedora | their Go is too old: install Go from https://go.dev/dl |
| Arch | `sudo pacman -S go git` |
| FreeBSD, Windows (untested) | Go from https://go.dev/dl, and git |

Check with `go version`.

**Steps**

1. Get Orbiton's source. The patch was made on commit `7f656ae`:

   ```bash
   git clone https://github.com/xyproto/orbiton.git ~/src/orbiton-rain
   ```

   ```bash
   cd ~/src/orbiton-rain && git checkout 7f656ae
   ```

2. Add the patch:

   ```bash
   sh "$PORTS/go/examples/orbiton/apply.sh" ~/src/orbiton-rain
   ```

3. Build it:

   ```bash
   cd ~/src/orbiton-rain/v2 && go build -o o .
   ```

4. Install it as `o` in `~/.local/bin` (make sure that folder is in your
   `PATH`):

   ```bash
   mkdir -p ~/.local/bin && cp ~/src/orbiton-rain/v2/o ~/.local/bin/o
   ```

**Turn it on:** it is off unless `ORBITON_RAIN` is set:

```bash
ORBITON_RAIN=1 o main.go
```

```bash
ORBITON_RAIN=rainbow o main.go
```

To have it every time, add `export ORBITON_RAIN=1` to `~/.zshrc` or
`~/.bashrc`.

**Settings** (environment variables, read when Orbiton starts):

| Variable | Values |
| --- | --- |
| `ORBITON_RAIN` | `1` for green, a colour as `RRGGBB`, or `rainbow`; unset means off |
| `ORBITON_RAIN_SPEED` | 1..10, default 3 |
| `ORBITON_RAIN_INTENSITY` | 1..10, default 10 |
| `ORBITON_RAIN_BG` | your terminal's background as `RRGGBB` (e.g. `1e1e2e`), for exact fading |

Most Orbiton themes use the terminal's own background, whose colour a
program cannot find out, so the trails fade toward black until you set
`ORBITON_RAIN_BG`.

**Remove it:** `rm ~/.local/bin/o`.

## micro

A small patch to micro's source and a micro built from it. micro's own Lua plugins cannot draw behind the text, which is
why this is a patch.

**You need** git, make and Go 1.19 or newer (building fetches micro's Go
packages, so you need a network connection).

| System | Install the tools |
| --- | --- |
| macOS | `brew install go` (git comes with `xcode-select --install`) |
| Debian 13, Ubuntu 24.04 or newer | `sudo apt install git make golang-go` |
| Fedora | `sudo dnf install git make golang` |
| Arch | `sudo pacman -S --needed git make go` |
| FreeBSD, Windows (untested) | git, make, and Go from https://go.dev/dl |

Check with `go version`.

**Steps**

1. Get micro's source. The patch was made on commit `6897560`:

   ```bash
   git clone https://github.com/micro-editor/micro.git ~/src/micro-rain
   ```

   ```bash
   cd ~/src/micro-rain && git checkout 6897560
   ```

2. Add the patch:

   ```bash
   sh "$PORTS/go/examples/micro/apply.sh" ~/src/micro-rain
   ```

3. Build it:

   ```bash
   cd ~/src/micro-rain && make build
   ```

4. Install it as `micro` in `~/.local/bin` (make sure that folder is in
   your `PATH`, and comes before any other micro):

   ```bash
   mkdir -p ~/.local/bin && cp ~/src/micro-rain/micro ~/.local/bin/micro
   ```

**Turn it on:** inside micro, press Ctrl-e and type

```
set digitalrain on
```

(`set digitalrain rainbow` for Rainbow Rain).

`set` saves it to `~/.config/micro/settings.json`, so it stays on.

**Settings** (Ctrl-e `set name value`, or in `settings.json`):

| Option | Values |
| --- | --- |
| `digitalrain` | `on` (green), a colour as `RRGGBB`, or `rainbow`; `off` turns it off |
| `digitalrainspeed` | 1..10, default 3 |
| `digitalrainintensity` | 1..10, default 10 |
| `digitalrainbg` | your terminal's background as `RRGGBB` (e.g. `1e1e2e`), for exact fading |

micro's default colour scheme uses the terminal's own background, whose
colour a program cannot find out, so the trails fade toward black until you
set `digitalrainbg` (or pick a scheme with its own background, such as
`set colorscheme monokai`). micro's cursor line keeps its plain colour
across the screen; `set cursorline off` gives that row rain too. If the
colours look banded, add `set truecolor on`.

**Remove it:** `rm ~/.local/bin/micro`, and `set digitalrain off` in any other
micro that reads the same settings.

## Kakoune

A small patch to Kakoune's terminal drawing and a Kakoune built from it.

**You need** git, make and a C++ compiler new enough for Kakoune (gcc 13 or
clang 16, or newer).

| System | Install the tools |
| --- | --- |
| macOS | `xcode-select --install` |
| Debian 13, Ubuntu 24.04 or newer | `sudo apt install git build-essential` |
| Fedora | `sudo dnf install git gcc-c++ make` |
| Arch | `sudo pacman -S --needed git base-devel` |
| FreeBSD (untested) | `pkg install git gmake` and use `gmake`; Windows: Kakoune does not run there |

**Steps**

1. Get Kakoune's source. The patch was made on commit `4599227`:

   ```bash
   git clone https://github.com/mawww/kakoune.git ~/src/kakoune-rain
   ```

   ```bash
   cd ~/src/kakoune-rain && git checkout 4599227
   ```

2. Add the patch:

   ```bash
   sh "$PORTS/cpp/examples/kakoune/apply.sh" ~/src/kakoune-rain
   ```

3. Build it (a few minutes):

   ```bash
   cd ~/src/kakoune-rain && make
   ```

4. Install it under `~/.local` (make sure `~/.local/bin` is in your
   `PATH`):

   ```bash
   cd ~/src/kakoune-rain && make install PREFIX="$HOME/.local"
   ```

**Turn it on:** add to `~/.config/kak/kakrc`:

```
set-option global ui_options digitalrain=on
```

or type `:set-option global ui_options digitalrain=rainbow` inside Kakoune.

**Settings**, all in `ui_options` (several at once, separated by spaces):

| Option | Values |
| --- | --- |
| `digitalrain` | `on` (green), a colour as `RRGGBB`, or `rainbow`; `off` or unset means off |
| `digitalrain_speed` | 1..10, default 3 |
| `digitalrain_intensity` | 1..10, default 10 |
| `digitalrain_bg` | your terminal's background as `RRGGBB`, for exact fading |

`set-option -add global ui_options digitalrain=rainbow` changes one setting
and keeps the others. Kakoune's default colour scheme uses the terminal's
own background, so the trails fade toward black until you set
`digitalrain_bg` (or use a scheme with its own background, such as
`colorscheme gruvbox-dark`).

**Remove it:** `cd ~/src/kakoune-rain && make uninstall PREFIX="$HOME/.local"`.

## GNU nano

A small patch to nano's source and a nano built from it.

nano draws through ncurses with the 256-colour palette only, so each
colour is the nearest of those 256: the trails fade in a few steps rather
than smoothly.

**You need** a C compiler, make, curl and ncurses with wide characters.
nano is built from its release tarball (a git checkout of nano needs many
more tools).

| System | Install the tools |
| --- | --- |
| macOS | `xcode-select --install` (macOS's own ncurses is used) |
| Debian 13, Ubuntu | `sudo apt install build-essential curl libncurses-dev` |
| Fedora | `sudo dnf install gcc make curl ncurses-devel` |
| Arch | `sudo pacman -S --needed base-devel curl ncurses` |
| FreeBSD (untested) | `pkg install curl`; the base system has the compiler and ncurses |

**Steps**

1. Get nano 9.3:

   ```bash
   mkdir -p ~/src && curl -fL https://ftp.gnu.org/gnu/nano/nano-9.3.tar.xz | tar -C ~/src -xJf -
   ```

2. Add the patch:

   ```bash
   sh "$PORTS/c/examples/nano/apply.sh" ~/src/nano-9.3
   ```

3. Build it and install it under `~/.local` (make sure `~/.local/bin` is
   in your `PATH`):

   ```bash
   cd ~/src/nano-9.3 && ./configure --prefix="$HOME/.local" && make && make install
   ```

**Turn it on:** it is off unless `NANO_DIGITAL_RAIN` is set:

```bash
NANO_DIGITAL_RAIN=on nano file.c
```

```bash
NANO_DIGITAL_RAIN=rainbow nano file.c
```

To have it every time, add `export NANO_DIGITAL_RAIN=on` to `~/.zshrc` or
`~/.bashrc`.

**Settings** (environment variables, read when nano starts):

| Variable | Values |
| --- | --- |
| `NANO_DIGITAL_RAIN` | `on` (green), a colour as `RRGGBB`, or `rainbow`; unset means off |
| `NANO_DIGITAL_RAIN_SPEED` | 1..10, default 3 |
| `NANO_DIGITAL_RAIN_INTENSITY` | 1..10, default 10 |
| `NANO_DIGITAL_RAIN_BG` | your terminal's background as `RRGGBB`, for exact fading |

nano draws on the terminal's own background, so the trails fade toward
black until you set `NANO_DIGITAL_RAIN_BG`. The rain moves while nano waits in the
editor, not while a prompt, the help or the file browser is open.

**Remove it:** `cd ~/src/nano-9.3 && make uninstall`.

## tilde

Tilde draws its windows with a library, libt3widget; the rain goes into a
patched copy of that library, and Tilde is built against it. Tilde itself
is not changed. Like nano, it has the 256-colour palette only, so the
trails fade in a few steps.

**You need** a C and C++ compiler, make, curl, pkg-config, GNU libtool,
libunistring, pcre2 and ncurses. Tilde and its six libraries are built
from their release tarballs.

| System | Install the tools |
| --- | --- |
| macOS | `xcode-select --install`, then `brew install libtool libunistring pcre2 pkgconf ncurses` |
| Debian 13, Ubuntu | `sudo apt install build-essential curl pkg-config libtool-bin libunistring-dev libpcre2-dev libncurses-dev` |
| Fedora | `sudo dnf install gcc-c++ make curl pkgconf libtool libunistring-devel pcre2-devel ncurses-devel` |
| Arch | `sudo pacman -S --needed base-devel curl libunistring pcre2 ncurses` |
| FreeBSD, Windows (untested) | the same libraries; Windows: only under WSL |

**Steps**

1. Download the seven tarballs (Tilde 1.1.3 and its libraries):

   ```bash
   mkdir -p ~/src/tilde-rain && cd ~/src/tilde-rain && for f in libtranscript-0.3.4 libt3config-1.0.0 libt3key-0.2.11 libt3window-0.4.2 libt3highlight-0.5.0 libt3widget-1.2.2 tilde-1.1.3; do curl -fLO "https://os.ghalkes.nl/dist/$f.tar.bz2" || break; done
   ```

2. Build and install them all in a folder of their own,
   `~/.local/tilde-rain`, with the patch added to libt3widget (about
   two minutes):

   ```bash
   sh "$PORTS/cpp/examples/tilde/build.sh" ~/src/tilde-rain "$HOME/.local/tilde-rain"
   ```

   It stops with the last lines of the log if a step fails; a missing
   library from the table above is the usual reason.

3. Put `tilde` on your `PATH` (make sure `~/.local/bin` is in it):

   ```bash
   mkdir -p ~/.local/bin && ln -sf ~/.local/tilde-rain/bin/tilde ~/.local/bin/tilde
   ```

**Turn it on:** it is off unless `TILDE_DIGITAL_RAIN` is set:

```bash
TILDE_DIGITAL_RAIN=on tilde file.c
```

```bash
TILDE_DIGITAL_RAIN=rainbow tilde file.c
```

To have it every time, add `export TILDE_DIGITAL_RAIN=on` to `~/.zshrc` or
`~/.bashrc`.

**Settings** (environment variables, read when Tilde starts):

| Variable | Values |
| --- | --- |
| `TILDE_DIGITAL_RAIN` | `on` (green), a colour as `RRGGBB`, or `rainbow`; unset means off |
| `TILDE_DIGITAL_RAIN_SPEED` | 1..10, default 3 |
| `TILDE_DIGITAL_RAIN_INTENSITY` | 1..10, default 10 |
| `TILDE_DIGITAL_RAIN_BG` | the colour the trails fade into, as `RRGGBB`, for colour schemes that use the terminal's background |

Tilde's own colour scheme has a blue background, which the trails fade
into as it is. With line wrapping on, a line that wraps keeps all
its rows plain.

**Remove it:** `rm -rf ~/.local/tilde-rain ~/.local/bin/tilde`. A
Tilde from your system's packages is untouched.

## VS Code (also VSCodium and Cursor)

A VS Code extension, in plain JavaScript (no npm, nothing to build).

VS Code extensions cannot draw behind the editor's text, so this extension
does what every background extension does: it adds a script to VS Code's
own window page, inside the app. That has two side effects, both harmless:

* VS Code then shows **"Your Code installation appears to be corrupt"**,
  because that page no longer matches its checksum. Nothing is broken.
  Close the message, or choose **Don't Show Again** (in recent versions it
  is under the message's gear icon).
* **A VS Code update puts the original page back**, and the rain is gone.
  The extension notices when VS Code starts and offers to install itself
  again: click **Install into VS Code**, then reload.

The extension keeps the original page, and its remove command puts it back
byte for byte.

**You need** VS Code 1.80 or newer (VSCodium and Cursor should work the
same; they are untested), installed where your account can change its
files, and `zip` or `python3` (macOS has both; on Linux one of them is
almost always there, else `sudo apt install zip`):

| System | What to check |
| --- | --- |
| macOS | VS Code in `/Applications` is fine (tested with 1.149: macOS let it change its files without asking). If the install command says macOS stopped it, open System Settings, Privacy & Security, **App Management**, turn on Visual Studio Code, and run the command again. |
| Linux, `.deb` or `.rpm` | VS Code lives in `/usr/share/code`, owned by root. Either make it yours once: `sudo chown -R "$USER" /usr/share/code` (an update may need it again), or use the `.tar.gz` download from https://code.visualstudio.com/download unpacked in your home folder (this is how it was tested). |
| Linux, Snap or Flatpak | the app's files are read-only: use the `.tar.gz` instead. |
| Windows (untested) | the user installer (in your profile) works the same; the steps use `sh`, so use Git Bash. |

**Steps**

1. Install the extension. Add `codium` for VSCodium or `cursor` for
   Cursor at the end. It packs the extension and has VS Code install it;
   on macOS it finds VS Code in Applications even when the `code`
   command is not set up. With the Linux `.tar.gz`, give the path of its
   `bin/code` instead (for example `~/VSCode-linux-x64/bin/code`):

   ```bash
   sh "$PORTS/js/examples/vscode/install.sh"
   ```

2. Quit VS Code completely and start it again.

3. Open the Command Palette (Cmd-Shift-P on macOS, Ctrl-Shift-P on Linux)
   and run **Digital Rain: Install into VS Code**.

4. Click **Reload Window** in the message that follows. The rain is on
   (green); close the "corrupt" message.

**Settings** (Settings, search "digital rain", or `settings.json`); changes
show within 2 seconds:

| Setting | Values |
| --- | --- |
| `digitalRain.color` | `"on"` (green), `"rainbow"`, a colour as `"#RRGGBB"`, or `"off"` |
| `digitalRain.speed` | 1..10, default 3 |
| `digitalRain.intensity` | 1..10, default 10 |
| `digitalRain.background` | a colour as `#RRGGBB` for the trails to fade into; empty uses the theme's editor background |

Every editor tab and split gets its own rain, cut around the text with the
3-cell margin. The line numbers, the minimap, the cursor line, selections
and search matches keep VS Code's own look.

**Remove it:** run **Digital Rain: Remove from VS Code**, reload the window,
then uninstall the extension from the Extensions view (or
`code --uninstall-extension helsing.digital-rain-background`).

## If something goes wrong

* **Colours are blocky or banded:** the editor is not using 24-bit colour.
  See "Use a terminal with 24-bit colour" above. nano and Tilde always
  use the 256-colour palette, so the trails fade in steps there.
* **A patch does not apply:** the editor's source has moved on since the
  tested commit. Check out the commit named in that editor's steps.
* **Boxes instead of katakana:** install a CJK font (see "Before you
  start").

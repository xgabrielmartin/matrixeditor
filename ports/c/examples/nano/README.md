# GNU nano: the Digital Rain background

A patch to nano's C source (nano has no plugin API).

**Status:** built and run on macOS and Linux, on the nano 9.3 release.

**Install:** follow [INSTALL.md](../../../INSTALL.md#gnu-nano). Short version:

```bash
sh apply.sh ~/src/nano-9.3 && cd ~/src/nano-9.3 && ./configure && make
```

then start it with `NANO_DIGITAL_RAIN=on nano file.c`.

## Files

| File | What |
| --- | --- |
| `backdrop.c` | the background: environment settings, the line rule, painting through ncurses, the 1/24 s wake-up |
| `nano.patch` | `src/winio.c` (paint before each screen update, wait with a timeout), `src/definitions.h` (ncurses' wide-character API), `src/Makefile.in` (`-lm`) |
| `apply.sh` | copies `backdrop.c` and the C core (`../../bgcore.c`, `bgcore.h`) into `src/` and applies the patch |

## Limits

* nano draws with ncurses' 256-colour palette only, so the heads and trails look right but the trails fade in steps rather than smoothly.
* nano draws on the terminal's own background, so the trails fade exactly only once you give it your terminal's background colour (its `bg` setting).
* The rain moves while nano waits in the editor, not while a prompt, the help or the file browser is open.

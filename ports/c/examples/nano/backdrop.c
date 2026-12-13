/*
 * backdrop.c: the Digital Rain background for GNU nano (https://nano-editor.org).
 *
 * Copyright (c) 2026 Helsing. MIT license (see ports/LICENSE).
 *
 * WHAT THIS NEEDS TO WORK IN NANO
 *
 *  - nano's source: the 9.3 release (nano-9.3.tar.xz).
 *  - This file in nano's src/ folder with the C core (ports/c/bgcore.c and
 *    bgcore.h). apply.sh in this folder copies the files and applies
 *    nano.patch.
 *  - nano.patch: small changes to three files. src/winio.c includes this
 *    file at its end (so no new file goes into nano's build), paints the
 *    rain just before nano shows a screen update, and lets the key wait
 *    wake up 24 times a second to move the rain. src/definitions.h asks
 *    curses for its wide-character calls (macOS declares them only when
 *    asked). src/Makefile.in links the maths library (-lm) the core uses.
 *  - curses with wide characters (ncursesw on Linux, the system curses on
 *    macOS). Without them this file builds to nothing and nano is as usual.
 *  - A terminal with 256 colours, a UTF-8 locale and a font with the
 *    half-width katakana (most terminals fall back to one). nano, through
 *    ncurses, knows only the 256-colour palette, so every colour here is the
 *    nearest of those 256: the trails fade in a few steps, not smoothly.
 *  - Nothing beyond the C standard library and ncurses, which nano already
 *    uses.
 *
 * HOW TO TURN IT ON
 *
 * nano's settings file has a fixed list of options, so this is set with
 * environment variables (read when nano starts):
 *
 *   NANO_DIGITAL_RAIN=on            green; RRGGBB for any colour; rainbow
 *                                   for Rainbow Rain; unset means off
 *   NANO_DIGITAL_RAIN_SPEED=3       1..10
 *   NANO_DIGITAL_RAIN_INTENSITY=10  1..10
 *   NANO_DIGITAL_RAIN_BG=1e1e2e     your terminal's background colour, as
 *                                   RRGGBB, for the trails to fade into:
 *                                   nano draws on the terminal's own
 *                                   background, whose colour it cannot
 *                                   know, so without this they fade to black
 *
 * The characters, the same as everywhere else:
 *   katakana (46): ｦ ｰ ｱ ｲ ｳ ｴ ｵ ｶ ｷ ｸ ｹ ｺ ｻ ｼ ｽ ｾ ｿ ﾀ ﾁ ﾂ ﾃ ﾄ ﾅ ﾆ ﾇ ﾈ ﾉ ﾊ ﾋ ﾌ ﾍ ﾎ ﾏ ﾐ ﾑ ﾒ ﾓ ﾔ ﾕ ﾖ ﾗ ﾘ ﾙ ﾚ ﾜ ﾝ
 *     (U+FF66, then U+FF70 to U+FF9D except U+FF9B, which reads as a box)
 *   digits (12): 0 1 2 3 4 5 6 7 8 9 Ƨ Ɛ ; symbols (13): + - * : = " . < > | ¦ ^ _
 *
 * HOW IT DRAWS
 *
 * nano draws into its text window (midwin) line by line, and ncurses sends
 * only what changed. Every time nano is about to show its updates (before
 * it waits for a key), this looks at each row of the text area, finds the
 * first and last cells nano put something in, keeps 3 plain cells either
 * side (the line rule, bg_solid_span) and paints the rain into the blank
 * cells outside. Rows past the end of the file are all rain. It only paints
 * a cell nano left blank in plain colours, or one it painted itself, so the
 * cursor line, the marked region, search matches and the line numbers keep
 * their own look (the line numbers are outside the text area anyway).
 * Because it reads what nano drew, tabs, wide characters, soft wrap and
 * sideways scrolling come out right. While nano waits for a key in the
 * editor, the wait wakes 24 times a second; when the rain moved, it is
 * painted again and shown.
 *
 * KNOWN LIMITS
 *
 *  - 256 colours only (see above).
 *  - The rain moves only while nano waits in the editor itself, not while a
 *    prompt, the help screen or the file browser is open.
 *  - In nano's --zero mode and other modes that clear messages on a timer,
 *    the rain keeps still until a key is pressed.
 */

#if !defined(NANO_TINY) && defined(CCHARW_MAX)

#include "bgcore.c"

#include <stdlib.h>
#include <time.h>

static struct {
	int checked, on;
	int speed, intensity;
	uint32_t color;       /* 0xRRGGBB or BG_RAIN_RAINBOW */
	int transparent;
	uint32_t base;
	bg_rain *rain;
	bg_cell *cells;
	int cols, rows;
	int fresh;            /* cells match the rain as it is now */
	double last;
	/* What was painted in each cell, so it can be told from nano's text. */
	wchar_t *painted_ch;
	short *painted_pair;
	/* Colour pairs: (fg index, bg index + 1) -> pair, allocated on use. */
	short *pairs;
	int next_pair, first_pair, last_pair;
} bd;

static double bd_now(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec + t.tv_nsec / 1e9;
}

static int bd_level(const char *name, int def)
{
	const char *v = getenv(name);
	int n = v ? atoi(v) : 0;
	return (n >= 1 && n <= 10) ? n : def;
}

/* RRGGBB (or #RRGGBB) into *out; FALSE if it is not one. */
static int bd_hex(const char *v, uint32_t *out)
{
	const char *hex = v[0] == '#' ? v + 1 : v;
	char *end;
	unsigned long c = strtoul(hex, &end, 16);

	if (strlen(hex) != 6 || *end != '\0')
		return FALSE;
	*out = (uint32_t)c;
	return TRUE;
}

static void bd_setup(void)
{
	const char *v = getenv("NANO_DIGITAL_RAIN");

	bd.checked = TRUE;
	if (v == NULL || !has_colors() || COLORS < 256 || !using_utf8)
		return;
	if (strcmp(v, "on") == 0)
		bd.color = BG_RAIN_DEFAULT;
	else if (strcmp(v, "rainbow") == 0)
		bd.color = BG_RAIN_RAINBOW;
	else if (!bd_hex(v, &bd.color))
		return;
	bd.speed = bd_level("NANO_DIGITAL_RAIN_SPEED", 3);
	bd.intensity = bd_level("NANO_DIGITAL_RAIN_INTENSITY", 10);
	v = getenv("NANO_DIGITAL_RAIN_BG");
	bd.transparent = !(v && bd_hex(v, &bd.base));
	use_default_colors();
	bd.first_pair = 1024;
	bd.last_pair = (COLOR_PAIRS < 32767 ? COLOR_PAIRS : 32767) - 1;
	if (bd.last_pair <= bd.first_pair)
		return;
	bd.pairs = calloc(256 * 257, sizeof(short));
	bd.rain = bg_rain_new((uint32_t)(bd_now() * 1000.0));
	if (!bd.pairs || !bd.rain)
		return;
	bd.next_pair = bd.first_pair;
	bd.last = bd_now();
	bd.on = TRUE;
}

/* The nearest of the 256 xterm colours (6x6x6 cube or grey ramp). */
static int bd_index(uint32_t c)
{
	static const int level[6] = {0, 95, 135, 175, 215, 255};
	int r = c >> 16 & 255, g = c >> 8 & 255, b = c & 255;
	int ci[3], cube = 16, i, best_cube, grey, gi, best_grey;
	int rgb[3] = {r, g, b};

	for (i = 0; i < 3; i++) {
		int v = rgb[i], k = v < 48 ? 0 : v < 115 ? 1 : (v - 35) / 40;
		ci[i] = k;
	}
	cube += 36 * ci[0] + 6 * ci[1] + ci[2];
	best_cube = (r - level[ci[0]]) * (r - level[ci[0]]) + (g - level[ci[1]]) * (g - level[ci[1]])
				+ (b - level[ci[2]]) * (b - level[ci[2]]);
	gi = ((r + g + b) / 3 - 3) / 10;
	gi = gi < 0 ? 0 : gi > 23 ? 23 : gi;
	grey = 8 + 10 * gi;
	best_grey = (r - grey) * (r - grey) + (g - grey) * (g - grey) + (b - grey) * (b - grey);
	return best_grey < best_cube ? 232 + gi : cube;
}

/* A colour pair for fg on bg (-1: the terminal's own background). */
static short bd_pair(int fg, int bg)
{
	short *slot = &bd.pairs[fg * 257 + bg + 1];

	if (*slot)
		return *slot;
	if (bd.next_pair > bd.last_pair) {
		/* All used up: start again (the screen is repainted right away). */
		memset(bd.pairs, 0, 256 * 257 * sizeof(short));
		bd.next_pair = bd.first_pair;
	}
	init_pair(bd.next_pair, fg, bg);
	return *slot = bd.next_pair++;
}

/* Paints the rain into midwin; leaves nano's cursor where it was. */
static void backdrop_draw(void)
{
	int cols = editwincols, rows = editwinrows, y, x, cy, cx;

	if (!bd.checked)
		bd_setup();
	if (!bd.on || midwin == NULL || cols <= 0 || rows <= 0)
		return;

	if (cols != bd.cols || rows != bd.rows) {
		bd.cols = cols;
		bd.rows = rows;
		bg_rain_resize(bd.rain, cols, rows);
		free(bd.cells);
		free(bd.painted_ch);
		free(bd.painted_pair);
		bd.cells = malloc(sizeof(bg_cell) * cols * rows);
		bd.painted_ch = calloc((size_t)cols * rows, sizeof(wchar_t));
		bd.painted_pair = calloc((size_t)cols * rows, sizeof(short));
		if (!bd.cells || !bd.painted_ch || !bd.painted_pair) {
			bd.on = FALSE;
			return;
		}
		bd.fresh = FALSE;
	}
	if (!bd.fresh) {
		bg_rain_paint(bd.rain, bd.base, bd.color, bd.intensity, bd.cells);
		bd.fresh = TRUE;
	}

	getyx(midwin, cy, cx);
	for (y = 0; y < rows; y++) {
		int first = -1, end = 0, from = 0, to = 0;
		char blank[1024];

		/* Which cells may get rain, and what did nano draw on this row? */
		for (x = 0; x < cols && x < (int)sizeof(blank); x++) {
			cchar_t cc;
			wchar_t wch[CCHARW_MAX + 1] = {0};
			attr_t attrs = 0;
			short pair = 0;
			size_t i = (size_t)y * cols + x;

			blank[x] = FALSE;
			if (mvwin_wch(midwin, y, margin + x, &cc) == ERR)
				continue;
			getcchar(&cc, wch, &attrs, &pair, NULL);
			attrs &= ~A_COLOR;
			if (wch[0] == L' ' && attrs == A_NORMAL && pair == 0)
				blank[x] = TRUE;
			else if (bd.painted_ch[i] != 0 && wch[0] == bd.painted_ch[i] && pair == bd.painted_pair[i])
				blank[x] = TRUE;
			else {
				bd.painted_ch[i] = 0;
				if (wch[0] != L' ') {
					if (first < 0)
						first = x;
					end = x + 1;
				}
			}
		}
		if (first >= 0)
			bg_solid_span(first, end, &from, &to);

		for (x = 0; x < cols && x < (int)sizeof(blank); x++) {
			size_t i = (size_t)y * cols + x;
			const bg_cell *c = &bd.cells[i];
			cchar_t cc;
			wchar_t glyph[2] = {(wchar_t)c->ch, 0};
			short pair;

			if (!blank[x])
				continue;
			if (x >= from && x < to) {
				/* Inside the line rule: plain again, if the rain was here. */
				if (bd.painted_ch[i] != 0) {
					mvwaddch(midwin, y, margin + x, ' ');
					bd.painted_ch[i] = 0;
				}
				continue;
			}
			pair = bd_pair(bd_index(c->fg), bd.transparent ? -1 : bd_index(c->bg));
			setcchar(&cc, glyph, A_NORMAL, pair, NULL);
			mvwadd_wch(midwin, y, margin + x, &cc);
			bd.painted_ch[i] = glyph[0];
			bd.painted_pair[i] = pair;
		}
	}
	wmove(midwin, cy, cx);
	wnoutrefresh(midwin);
}

/* wgetch() for the key wait: in the editor, wakes 24 times a second and
 * moves the rain until a key comes. */
static int backdrop_wgetch(WINDOW *frame, bool timed)
{
	int input;

	if (!bd.checked)
		bd_setup();
	if (!bd.on || timed || frame != midwin || currmenu != MMAIN)
		return wgetch(frame);

	wtimeout(frame, 1000 / 24);
	while ((input = wgetch(frame)) == ERR && !the_window_resized) {
		double now = bd_now();
		if (bg_rain_advance(bd.rain, now - bd.last, bd.speed)) {
			bd.fresh = FALSE;
			backdrop_draw();
			doupdate();
		}
		bd.last = now;
	}
	wtimeout(frame, -1);
	return input;
}

#else

static void backdrop_draw(void) {}
static int backdrop_wgetch(WINDOW *frame, bool timed) { (void)timed; return wgetch(frame); }

#endif

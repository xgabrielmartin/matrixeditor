/*
 * backdrop.c: the Digital Rain background for terminal Vim (a patch, not a
 * plugin: Vim has no layer behind its text, so this hooks its screen code).
 *
 * At the end of every update_screen() this paints the background into the
 * cells the line rule gives it: the blank part before a line's first
 * character, everything after its last (3 cells of theme background kept
 * either side), blank lines, and the `~` rows past the end of the buffer.
 * It only ever paints a cell that Vim left blank with the default colours
 * (or EndOfBuffer's, on the `~` rows), or that it painted itself before, so the cursor line, visual
 * selection, 'list' characters, 'colorcolumn', popups and so on keep their
 * own look. screen_puts_len() compares with what is on the screen, so only
 * changed cells are sent to the terminal.
 *
 * To install: apply.sh in this folder copies this file and the C core
 * into a Vim checkout's src/ and applies vim.patch; ../../../INSTALL.md has
 * every step, from the tools to the vimrc lines.
 *
 * Needs 'termguicolors'. Settings are global variables:
 *
 *   let g:backdrop = 'on'            " 'on' or 'off'
 *   let g:backdrop_color = '00ff00'  " rain colour, or 'rainbow'
 *   let g:backdrop_intensity = 10    " 1-10
 *   let g:backdrop_speed = 3         " 1-10
 *
 * and a timer keeps it moving (see backdrop.vim). The whole screen is one
 * layer, so the rain runs on across split windows.
 */
#include "vim.h"

#if defined(FEAT_TERMGUICOLORS) && defined(FEAT_TERMINAL)

#include "bgcore.h"

#include <sys/time.h>

static bg_rain *rain;
static bg_cell *cells;
static int cols, rows;
/* The attributes this file has handed out: a cell with one of them is a
 * background cell, wherever Vim's scrolling has moved it since. */
static char_u ours[MAX_TYPENR + 1];
static double last_time = -1.0;

/* (fg, bg) -> attr cache: Vim's own lookup is a linear search. */
#define CACHE_SIZE 8192
static struct {
    uint64_t key;
    int attr;
} cache[CACHE_SIZE];

static char_u *var(char *name) {
    return get_var_value((char_u *)name);
}

static int var_int(char *name, int def) {
    char_u *v = var(name);
    return v != NULL && *v != NUL ? atoi((char *)v) : def;
}

static double now(void) {
    struct timeval tv;
    gettimeofday(&tv, NULL);
    return tv.tv_sec + tv.tv_usec / 1e6;
}

/* A highlight attribute for one fg/bg pair (bg INVALCOLOR: see-through). */
static int attr_for(uint32_t fg, guicolor_T bg) {
    uint64_t key = ((uint64_t)fg << 25) | (bg == INVALCOLOR ? (1u << 24) : (uint64_t)bg);
    unsigned slot = (unsigned)((key * 0x9E3779B97F4A7C15ull) >> 51) % CACHE_SIZE;
    attrentry_T *e;
    /* Vim clears its tables now and then (":hi clear", too many entries):
     * check the cached entry still means what it meant. */
    if (cache[slot].key == key + 1) {
        e = syn_cterm_attr2entry(cache[slot].attr);
        if (e != NULL && e->ae_u.cterm.fg_rgb == (guicolor_T)fg && e->ae_u.cterm.bg_rgb == bg)
            return cache[slot].attr;
        /* The numbers were reused: forget which ones were ours. */
        vim_memset(ours, 0, sizeof ours);
    }
    cache[slot].key = key + 1;
    cache[slot].attr = get_tgc_attr_idx(0, (guicolor_T)fg, bg);
    if (cache[slot].attr > 0 && cache[slot].attr <= MAX_TYPENR)
        ours[cache[slot].attr] = 1;
    return cache[slot].attr;
}

static void drop_layers(void) {
    bg_rain_free(rain);
    rain = NULL;
    cols = rows = 0;
}

/* Paints screen row r from column x0 for width cells, leaving [from, to)
 * (window text columns) to Vim. */
static void paint_row(int r, int x0, int width, int from, int to, uint32_t base, guicolor_T bg_mode, int blank_attr) {
    int x;
    for (x = 0; x < width; x++) {
        int c = x0 + x;
        unsigned off;
        int at = r * cols + c, mine;
        const bg_cell *cell;
        sattr_T a;
        if (x >= from && x < to)
            continue;
        if (r >= rows || c >= cols)
            return;
        off = LineOffset[r] + c;
        cell = &cells[at];
        /* A cell Vim left blank, or one painted here before. */
        a = ScreenAttrs[off];
        mine = a > 0 && ours[a];
        if (!mine && !((a == 0 || a == blank_attr) && ScreenLines[off] == ' ' && (!enc_utf8 || ScreenLinesUC[off] == 0)))
            continue;
        if (cell->ch == ' ' && cell->bg == base) {
            /* Nothing here this frame: back to Vim's own blank. */
            if (mine)
                screen_puts_len((char_u *)" ", 1, r, c, 0);
        } else {
            char_u buf[MB_MAXBYTES + 1];
            int n = utf_char2bytes((int)cell->ch, buf);
            /* The rain keeps the theme background, or none at all on a
             * see-through terminal. */
            guicolor_T bg = bg_mode == INVALCOLOR && cell->bg == base ? INVALCOLOR : (guicolor_T)cell->bg;
            int attr = attr_for(cell->fg, bg);
            screen_puts_len(buf, n, r, c, attr);
        }
    }
}

/* Called at the end of update_screen(). */
void backdrop_draw(void) {
    char_u *kind = var("g:backdrop");
    int speed, intensity;
    uint32_t base, color;
    guicolor_T bg_mode;
    char_u *cv;
    win_T *wp;
    double t, dt;

    if (!p_tgc || kind == NULL || STRCMP(kind, "on") != 0) {
        if (rain) {
            drop_layers();
            redraw_all_later(UPD_CLEAR); /* take the background away */
        }
        return;
    }
    if (cols != Columns || rows != Rows || !rain) {
        size_t n = (size_t)Columns * Rows;
        if (!rain) {
            rain = bg_rain_new((uint32_t)(now() * 1000.0));
            if (!rain)
                return;
        }
        cols = Columns;
        rows = Rows;
        bg_rain_resize(rain, cols, rows);
        vim_free(cells);
        cells = ALLOC_MULT(bg_cell, n);
        if (!cells) {
            drop_layers();
            return;
        }
    }

    t = now();
    dt = last_time < 0 ? 0.0 : t - last_time;
    last_time = t;
    speed = var_int("g:backdrop_speed", 3);
    intensity = var_int("g:backdrop_intensity", 10);
    /* The theme background, or none at all for a see-through terminal. */
    bg_mode = cterm_normal_bg_gui_color;
    base = bg_mode == INVALCOLOR ? 0x000000 : (uint32_t)bg_mode;
    cv = var("g:backdrop_color");
    color = cv == NULL || *cv == NUL ? BG_RAIN_DEFAULT
          : STRCMP(cv, "rainbow") == 0 ? BG_RAIN_RAINBOW
          : (uint32_t)strtoul((char *)cv, NULL, 16);
    bg_rain_advance(rain, dt, speed);
    bg_rain_paint(rain, base, color, intensity, cells);

    FOR_ALL_WINDOWS(wp) {
        int off = win_col_off(wp), x0 = wp->w_wincol + off, width = wp->w_width - off;
        int y0 = W_WINROW(wp), row = 0, i;
        if (width <= 0 || wp->w_lines == NULL)
            continue;
        for (i = 0; i < wp->w_lines_valid && row < wp->w_height; i++) {
            wline_T *wl = &wp->w_lines[i];
            char_u *line;
            int len, lead = 0, end, from = 0, to = 0;
            if (!wl->wl_valid)
                break;
            line = ml_get_buf(wp->w_buffer, wl->wl_lnum, FALSE);
            len = (int)STRLEN(line);
            end = len;
            while (lead < len && (line[lead] == ' ' || line[lead] == TAB))
                lead++;
            while (end > lead && (line[end - 1] == ' ' || line[end - 1] == TAB))
                end--;
            if (lead < len) {
                /* Vim's own widths: tabs, wide characters, 'vartabstop'. */
                int first = win_linetabsize(wp, wl->wl_lnum, line, lead);
                int last = win_linetabsize(wp, wl->wl_lnum, line, end);
                bg_solid_span(first, last, &from, &to);
                from -= wp->w_leftcol;
                to -= wp->w_leftcol;
            }
            /* Only the first screen row of a wrapped line gets background. */
            paint_row(y0 + row, x0, width, from, to, base, bg_mode, 0);
            row += wl->wl_size ? wl->wl_size : 1;
        }
        /* The `~` rows past the end of the buffer: keep the `~` itself. Vim
         * fills them with the EndOfBuffer colours rather than the default. */
        for (; row < wp->w_height; row++)
            paint_row(y0 + row, x0, width, 0, 1, base, bg_mode, HL_ATTR(HLF_EOB));
    }
}

#else
void backdrop_draw(void) {}
#endif

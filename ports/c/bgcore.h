/*
 * bgcore: the Digital Rain background (and Rainbow Rain) for text editors.
 *
 * A dependency-free C99 core (only the C standard library). It never draws
 * anything itself: each frame it fills a grid of cells, one per screen
 * position, saying what goes *behind* the editor's text. The line rule
 * (bg_line_span / bg_solid_span) says which cells the editor keeps for its
 * own text on the theme background.
 *
 * Everything here follows ../SPEC.md. Build with -ffp-contract=off so the
 * results match the golden frames bit for bit.
 *
 * Typical use, 24 times a second:
 *
 *     bg_rain *r = bg_rain_new(seed);
 *     bg_rain_resize(r, cols, rows);
 *     ...
 *     if (bg_rain_advance(r, dt, speed)) {
 *         bg_rain_paint(r, theme_bg, BG_RAIN_DEFAULT, intensity, cells);
 *         ... draw cells where the line rule shows background ...
 *     }
 */
/*
 * INTEGRATING INTO AN EDITOR: what your editor has to give this core
 *
 *  1. Drawing one cell. A way to put a character with a 24-bit foreground
 *     and background at screen position (x, y), after the editor has drawn
 *     its own text (or underneath it). Truecolor terminal needed; without
 *     it, map the colours to the nearest of 256 yourself.
 *  2. The theme background, as 0xRRGGBB. The rain's cells always carry it
 *     as their background; if the theme has none (a see-through terminal),
 *     pass 0 and draw the cells with no background at all.
 *  3. A timer, about 24 times a second, that calls bg_rain_advance(dt, speed)
 *     with dt = seconds since the last call, then bg_rain_paint, then asks the
 *     editor to redraw. bg_rain_advance returns false when nothing moved.
 *  4. For each visible row, the text of the buffer line shown there (or
 *     nothing for rows past the end of the file), the tab width and the
 *     horizontal scroll. bg_line_span turns a line into the columns the
 *     editor keeps for its text; everything else is background.
 *  5. A rain colour: 0xRRGGBB (one of BG_RAIN_PALETTE or any other), or
 *     BG_RAIN_RAINBOW for Rainbow Rain.
 *
 * THE FRAME, in short
 *
 *     bg_rain_resize(screen_cols, screen_rows)   on start and on every resize
 *     bg_rain_advance(dt, speed); bg_rain_paint(...)   fills cells[y * cols + x]
 *     for each visible row y of each window:
 *         from, to = bg_line_span(line, tab_width) minus horizontal scroll
 *         for each text column x outside [from, to):
 *             if the editor left that cell blank on the theme background:
 *                 draw cells[screen_y * cols + screen_x]
 *
 * The cell grid covers the whole screen, so the rain runs on across split
 * windows: index it by screen position, not window position. Only paint
 * cells the editor left plain, so the cursor line, selections and
 * diagnostics keep their own look. Speed and intensity are levels 1..10.
 * Working examples for real editors are in examples/ (see its READMEs).
 */
#ifndef BGCORE_H
#define BGCORE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* One screen cell: a Unicode code point and two 0xRRGGBB colours. */
typedef struct {
    uint32_t ch;
    uint32_t fg;
    uint32_t bg;
} bg_cell;

/* Levels are 1..10; anything outside is clamped. */
#define BG_LEVELS 10

/* ------------------------------------------------------------ helpers */

/* Intensity 1..10 as a blend strength 0.05..1. */
double bg_strength(int level);

/* Blend two 0xRRGGBB colours; t is clamped to 0..1. */
uint32_t bg_mix(uint32_t a, uint32_t b, double t);

/* The one random source: a stateless hash of three integers to [0, 1).
 * seed < 2^31, a < 2^40, b < 2^30. */
double bg_hash01(uint64_t seed, uint64_t a, uint64_t b);

/* ------------------------------------------------------------ digital rain */

#define BG_RAIN_DEFAULT 0x00ff00u   /* the colour as installed */
#define BG_RAIN_RAINBOW 0x01000000u /* Rainbow Rain: not a colour, a mode */

/* The 36 Rain Color swatches, row by row (light to dark, 9 hues a row). */
extern const uint32_t BG_RAIN_PALETTE[36];

typedef struct bg_rain bg_rain;

bg_rain *bg_rain_new(uint32_t seed);
void bg_rain_free(bg_rain *r);
/* Keeps what overlaps; new columns get a drop somewhere above the screen.
 * Returns 0 if memory ran out (the rain is then empty but still usable). */
int bg_rain_resize(bg_rain *r, int cols, int rows);
/* dt: wall seconds since the last call. Returns 1 if the rain moved. */
int bg_rain_advance(bg_rain *r, double dt, int speed_level);
/* Fills out[cols * rows] (row by row). color: 0xRRGGBB or BG_RAIN_RAINBOW. */
void bg_rain_paint(const bg_rain *r, uint32_t base, uint32_t color, int intensity_level, bg_cell *out);

/* ------------------------------------------------------------ line rule */

/* The solid (theme background) span of a line in display columns, given the
 * display column of its first visible character and the column just after
 * its last. Background shows outside [*from, *to). */
void bg_solid_span(int first, int end, int *from, int *to);

/* Measures a UTF-8 line (tabs to multiples of tab_width, East Asian wide
 * characters as 2) and gives its solid span. A blank line gives an empty
 * span (0, 0). */
void bg_line_span(const char *utf8, size_t len, int tab_width, int *from, int *to);

/* Display width of one code point under the spec's simple rule (not tabs). */
int bg_char_width(uint32_t cp);

#ifdef __cplusplus
}
#endif

#endif

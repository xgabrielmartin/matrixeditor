/*
 * bgcore.c: the C core. See bgcore.h for the API and ../SPEC.md for the
 * rules; section names below match the spec's.
 */
#include "bgcore.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

/* ================================================================ helpers */

static const double STRENGTH[BG_LEVELS] = {0.05, 0.09, 0.14, 0.20, 0.27, 0.35, 0.45, 0.57, 0.75, 1.0};

static int clamp_level(int level) {
    return level < 1 ? 1 : level > BG_LEVELS ? BG_LEVELS : level;
}

static double clampd(double v, double lo, double hi) {
    return v < lo ? lo : v > hi ? hi : v;
}

/* The spec's round: only ever used on non-negative values. */
static double round_half_up(double v) {
    return floor(v + 0.5);
}

double bg_strength(int level) {
    return STRENGTH[clamp_level(level) - 1];
}

uint32_t bg_mix(uint32_t a, uint32_t b, double t) {
    uint32_t out = 0;
    int shift;
    t = clampd(t, 0.0, 1.0);
    for (shift = 16; shift >= 0; shift -= 8) {
        double x = (double)((a >> shift) & 0xff);
        double y = (double)((b >> shift) & 0xff);
        out |= (uint32_t)round_half_up(x + (y - x) * t) << shift;
    }
    return out;
}

/* hash01: integer only, every value below 2^53, so Lua gets the same bits. */
#define HASH_P 67108859ull

static uint64_t hash_mix(uint64_t h) {
    h %= HASH_P;
    h = (h * h + 11) % HASH_P;
    h = (h * 40503 + h / 4093 + 7) % HASH_P;
    h = (h * h + 23) % HASH_P;
    return h;
}

double bg_hash01(uint64_t seed, uint64_t a, uint64_t b) {
    uint64_t h = hash_mix(hash_mix(hash_mix(seed) + a) + b * 977 + 1);
    return (double)h / (double)HASH_P;
}

/* ================================================================ digital rain */

const uint32_t BG_RAIN_PALETTE[36] = {
    0xffffff, 0xff9a9a, 0xffc48a, 0xfff08a, 0xa6ffb0, 0x9af6ff, 0x9abaff, 0xd2a6ff, 0xffa6e0,
    0xc0c0c0, 0xff3b3b, 0xff8c1a, 0xffe01a, 0x39ff14, 0x1af0ff, 0x3b7bff, 0xa64dff, 0xff4dc4,
    0x8a8a8a, 0xd62020, 0xd96d00, 0xd4b400, 0x1fbf3a, 0x00b8c4, 0x1f5ad6, 0x7a2fd6, 0xd62f9a,
    0x555555, 0x8f1414, 0x914800, 0x8c7700, 0x137a25, 0x00757d, 0x143a8f, 0x4f1d8f, 0x8f1f66,
};

static const double SPEED_RAIN[BG_LEVELS] = {0.10, 0.15, 0.225, 0.30, 0.40, 0.55, 0.70, 0.90, 1.15, 1.55};

#define RAIN_SLOTS 3000
#define RAIN_STEPS_PER_SEC 24.0
#define RAIN_RESET 0.975
#define RAIN_TOP_ONLY_SECS 7.5
#define RAIN_HEAD_LIFT 0.5
#define RAIN_GONE 77 /* 0.95^77 < 2%: the glyph has faded away */
#define RAINBOW_LEN 36

/*
 * The characters, 71 in all, each one cell wide:
 *   katakana (46): ｦ ｰ ｱ ｲ ｳ ｴ ｵ ｶ ｷ ｸ ｹ ｺ ｻ ｼ ｽ ｾ ｿ ﾀ ﾁ ﾂ ﾃ ﾄ ﾅ ﾆ
 *                  ﾇ ﾈ ﾉ ﾊ ﾋ ﾌ ﾍ ﾎ ﾏ ﾐ ﾑ ﾒ ﾓ ﾔ ﾕ ﾖ ﾗ ﾘ ﾙ ﾚ ﾜ ﾝ
 *     (U+FF66, then U+FF70 to U+FF9D except U+FF9B ﾛ, which reads as a box)
 *   digits (12):   0 1 2 3 4 5 6 7 8 9 Ƨ Ɛ
 *   symbols (13):  + - * : = " . < > | ¦ ^ _
 */
/* The pick table (Glyphs): 95% katakana, 3 1/3% digits, 1 2/3% symbols. */
static uint32_t rain_table[RAIN_SLOTS];
/* FADE[n] = 0.95^n by repeated multiplication. */
static double rain_fade[RAIN_GONE + 1];

static void rain_tables(void) {
    static int ready = 0;
    uint32_t kana[46], i, k, n = 0;
    static const uint32_t digits[12] = {'0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 0x01A7, 0x0190};
    static const uint32_t symbols[13] = {'+', '-', '*', ':', '=', '"', '.', '<', '>', '|', 0x00A6, '^', '_'};
    if (ready)
        return;
    kana[0] = 0xFF66; /* ｦ, then ｰ and ｱ to ﾝ, without ﾛ (it reads as a box) */
    for (i = 0, k = 1; i < 46; i++)
        if (0xFF70 + i != 0xFF9B)
            kana[k++] = 0xFF70 + i;
    for (i = 0; i < 2850; i++)
        rain_table[n++] = kana[i % 46];
    for (i = 0; i < 100; i++)
        rain_table[n++] = digits[i % 12];
    for (i = 0; i < 50; i++)
        rain_table[n++] = symbols[i % 13];
    rain_fade[0] = 1.0;
    for (i = 1; i <= RAIN_GONE; i++)
        rain_fade[i] = rain_fade[i - 1] * 0.95;
    ready = 1;
}

typedef struct {
    uint32_t ch;
    int16_t age; /* -1: empty */
    uint8_t hue;
} rain_cell;

struct bg_rain {
    int cols, rows;
    int *drops;
    rain_cell *cells;
    uint8_t *hues;
    double acc, rained;
    uint64_t seed, counter;
};

/* The random stream: hash01(seed, n, 7) for n = 0, 1, 2, ... */
static double rain_rand(bg_rain *r) {
    return bg_hash01(r->seed, r->counter++, 7);
}

static int rain_below(bg_rain *r, int k) {
    return (int)floor(rain_rand(r) * k);
}

bg_rain *bg_rain_new(uint32_t seed) {
    bg_rain *r = calloc(1, sizeof *r);
    rain_tables();
    if (r)
        r->seed = seed & 0x7fffffffu;
    return r;
}

void bg_rain_free(bg_rain *r) {
    if (!r)
        return;
    free(r->drops);
    free(r->cells);
    free(r->hues);
    free(r);
}

int bg_rain_resize(bg_rain *r, int cols, int rows) {
    int x, y;
    size_t n;
    int *drops;
    rain_cell *cells;
    uint8_t *hues;
    if (cols < 0)
        cols = 0;
    if (rows < 0)
        rows = 0;
    n = (size_t)cols * (size_t)rows;
    drops = malloc(sizeof *drops * (cols ? cols : 1));
    hues = malloc(cols ? cols : 1);
    cells = malloc(sizeof *cells * (n ? n : 1));
    if (!drops || !hues || !cells) {
        free(drops);
        free(hues);
        free(cells);
        return 0;
    }
    for (size_t i = 0; i < n; i++)
        cells[i].age = -1, cells[i].ch = ' ', cells[i].hue = 0;
    for (y = 0; y < rows && y < r->rows; y++)
        for (x = 0; x < cols && x < r->cols; x++)
            cells[y * cols + x] = r->cells[y * r->cols + x];
    /* Columns in order, so the random stream is used the same everywhere. */
    for (x = 0; x < cols; x++) {
        drops[x] = x < r->cols && r->drops[x] < r->rows ? r->drops[x] : rows;
        hues[x] = x < r->cols ? r->hues[x] : (uint8_t)(x % RAINBOW_LEN);
    }
    free(r->drops);
    free(r->cells);
    free(r->hues);
    r->drops = drops;
    r->cells = cells;
    r->hues = hues;
    r->cols = cols;
    r->rows = rows;
    return 1;
}

/* A new stream in column x: the next colour neither neighbour is using. */
static void rain_next_hue(bg_rain *r, int x) {
    int left = x > 0 ? r->hues[x - 1] : -1;
    int right = x + 1 < r->cols ? r->hues[x + 1] : -1;
    int h = r->hues[x];
    do
        h = (h + 1) % RAINBOW_LEN;
    while (h == left || h == right);
    r->hues[x] = (uint8_t)h;
}

/* Where a new stream starts: the top at first, later anywhere. */
static int rain_entry_row(bg_rain *r) {
    int above = r->rows / 2;
    if (r->rained < RAIN_TOP_ONLY_SECS)
        return 0;
    return rain_below(r, r->rows + above) - above;
}

static void rain_step(bg_rain *r) {
    size_t i, n = (size_t)r->cols * (size_t)r->rows;
    int x;
    /* 1. Everything fades; glyphs past 2% are gone. */
    for (i = 0; i < n; i++) {
        if (r->cells[i].age >= 0 && ++r->cells[i].age >= RAIN_GONE)
            r->cells[i].age = -1;
    }
    /* 2. Every drop lands a glyph and moves down; one past the bottom may
     * start again. */
    for (x = 0; x < r->cols; x++) {
        int d = r->drops[x];
        if (d >= 0 && d < r->rows) {
            rain_cell *c = &r->cells[d * r->cols + x];
            c->ch = rain_table[rain_below(r, RAIN_SLOTS)];
            c->age = 0;
            c->hue = r->hues[x];
        }
        if (d >= r->rows && rain_rand(r) > RAIN_RESET) {
            r->drops[x] = rain_entry_row(r);
            rain_next_hue(r, x);
        } else {
            r->drops[x] = d + 1;
        }
    }
}

int bg_rain_advance(bg_rain *r, double dt, int speed_level) {
    int n = 0;
    double secs = dt < 0.25 ? dt : 0.25;
    double d = secs * SPEED_RAIN[clamp_level(speed_level) - 1];
    r->rained += secs;
    r->acc += d * RAIN_STEPS_PER_SEC;
    while (r->acc >= 1.0 && n < 8) {
        rain_step(r);
        r->acc -= 1.0;
        n++;
    }
    if (r->acc > 1.0)
        r->acc = 1.0;
    return n > 0;
}

void bg_rain_paint(const bg_rain *r, uint32_t base, uint32_t color, int intensity_level, bg_cell *out) {
    size_t i, n = (size_t)r->cols * (size_t)r->rows;
    double s = bg_strength(intensity_level);
    /* Show the fade in steps of k (fainter settings need fewer shades), so a
     * glyph changes colour only every k steps: less terminal traffic. */
    double k = clampd(round_half_up(3.0 / sqrt(s > 0.01 ? s : 0.01)), 3.0, 8.0);
    int ki = (int)k;
    for (i = 0; i < n; i++) {
        const rain_cell *c = &r->cells[i];
        uint32_t col;
        double a;
        out[i].ch = ' ';
        out[i].fg = base;
        out[i].bg = base;
        if (c->age < 0)
            continue;
        /* Rainbow Rain: the colour of the stream that left the glyph. */
        col = color == BG_RAIN_RAINBOW ? BG_RAIN_PALETTE[c->hue % RAINBOW_LEN] : color;
        if (c->age == 0) /* the head of a stream is a brighter shade */
            col = bg_mix(col, 0xffffff, RAIN_HEAD_LIFT);
        a = rain_fade[(c->age / ki) * ki] * s;
        if (a < 0.03)
            continue;
        out[i].ch = c->ch;
        out[i].fg = bg_mix(base, col, a);
    }
}

/* ================================================================ line rule */

void bg_solid_span(int first, int end, int *from, int *to) {
    *from = first - 3 > 0 ? first - 3 : 0;
    *to = end + 3;
}

int bg_char_width(uint32_t c) {
    static const uint32_t WIDE[][2] = {
        {0x1100, 0x115F}, {0x2E80, 0x303E}, {0x3041, 0x33FF}, {0x3400, 0x4DBF}, {0x4E00, 0x9FFF},
        {0xA000, 0xA4CF}, {0xAC00, 0xD7A3}, {0xF900, 0xFAFF}, {0xFE30, 0xFE4F}, {0xFF00, 0xFF60},
        {0xFFE0, 0xFFE6}, {0x1F300, 0x1F64F}, {0x1F900, 0x1F9FF}, {0x20000, 0x3FFFD},
    };
    size_t i;
    for (i = 0; i < sizeof WIDE / sizeof WIDE[0]; i++)
        if (c >= WIDE[i][0] && c <= WIDE[i][1])
            return 2;
    return 1;
}

/* Reads one UTF-8 code point; a bad byte counts as one code point. */
static uint32_t utf8_next(const unsigned char *s, size_t len, size_t *i) {
    unsigned char b = s[*i];
    int extra = b >= 0xF0 ? 3 : b >= 0xE0 ? 2 : b >= 0xC0 ? 1 : 0;
    uint32_t c = extra == 3 ? b & 0x07u : extra == 2 ? b & 0x0Fu : extra == 1 ? b & 0x1Fu : b;
    size_t k;
    if (*i + extra >= len) { /* cut off at the end of the line */
        (*i)++;
        return b;
    }
    for (k = 1; k <= (size_t)extra; k++) {
        if ((s[*i + k] & 0xC0) != 0x80) {
            (*i)++;
            return b;
        }
        c = (c << 6) | (s[*i + k] & 0x3Fu);
    }
    *i += 1 + extra;
    return c;
}

void bg_line_span(const char *utf8, size_t len, int tab_width, int *from, int *to) {
    const unsigned char *s = (const unsigned char *)utf8;
    size_t i = 0;
    int col = 0, first = -1, end = 0;
    if (tab_width < 1)
        tab_width = 1;
    while (i < len) {
        uint32_t c = utf8_next(s, len, &i);
        int w = c == '\t' ? tab_width - col % tab_width : bg_char_width(c);
        if (c != ' ' && c != '\t') {
            if (first < 0)
                first = col;
            end = col + w;
        }
        col += w;
    }
    if (first < 0) {
        *from = *to = 0; /* blank: all background */
        return;
    }
    bg_solid_span(first, end, from, to);
}

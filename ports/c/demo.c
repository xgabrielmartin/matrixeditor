/*
 * demo: the Digital Rain background in a plain truecolor terminal, with some sample
 * text on top, drawn the way an editor should (the line rule).
 *
 *   make demo
 *   ./demo [RRGGBB|rainbow]      e.g. ./demo 9f3044; default green
 *
 * Ctrl+C quits. POSIX only (terminal size and sleeping); the core is not.
 */
#define _POSIX_C_SOURCE 200809L
#include "bgcore.h"

#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>

static volatile sig_atomic_t quit = 0;
static void on_int(int sig) {
    (void)sig;
    quit = 1;
}

static const char *SAMPLE[] = {
    "/* Rain falls on the first line too. */",
    "#include <stdio.h>",
    "",
    "int main(void)",
    "{",
    "    for (int i = 0; i < 3; i++)",
    "        printf(\"%d\\n\", i);   ",
    "",
    "    return 0;",
    "}",
};
#define SAMPLE_N (sizeof SAMPLE / sizeof SAMPLE[0])

#define THEME_BG 0x101c14u
#define THEME_FG 0xc8e6c8u

/* Writes a code point as UTF-8. */
static void put_utf8(uint32_t c) {
    char b[4];
    int n;
    if (c < 0x80) b[0] = (char)c, n = 1;
    else if (c < 0x800) b[0] = (char)(0xC0 | c >> 6), b[1] = (char)(0x80 | (c & 0x3F)), n = 2;
    else if (c < 0x10000) b[0] = (char)(0xE0 | c >> 12), b[1] = (char)(0x80 | ((c >> 6) & 0x3F)), b[2] = (char)(0x80 | (c & 0x3F)), n = 3;
    else b[0] = (char)(0xF0 | c >> 18), b[1] = (char)(0x80 | ((c >> 12) & 0x3F)), b[2] = (char)(0x80 | ((c >> 6) & 0x3F)), b[3] = (char)(0x80 | (c & 0x3F)), n = 4;
    fwrite(b, 1, (size_t)n, stdout);
}

static void colors(uint32_t fg, uint32_t bg) {
    printf("\x1b[38;2;%u;%u;%u;48;2;%u;%u;%um", fg >> 16, (fg >> 8) & 255, fg & 255, bg >> 16, (bg >> 8) & 255, bg & 255);
}

int main(int argc, char **argv) {
    uint32_t color = BG_RAIN_DEFAULT;
    int cols = 0, rows = 0;
    bg_rain *rain;
    bg_cell *cells = NULL;
    struct timespec frame = {0, 1000000000L / 24};
    if (argc > 1)
        color = strcmp(argv[1], "rainbow") == 0 ? BG_RAIN_RAINBOW : (uint32_t)strtoul(argv[1], NULL, 16);
    rain = bg_rain_new((uint32_t)time(NULL));
    signal(SIGINT, on_int);
    printf("\x1b[?1049h\x1b[?25l");
    while (!quit) {
        struct winsize ws;
        int x, y, w = 80, h = 24;
        if (ioctl(STDOUT_FILENO, TIOCGWINSZ, &ws) == 0 && ws.ws_col && ws.ws_row)
            w = ws.ws_col, h = ws.ws_row;
        if (w != cols || h != rows) {
            cols = w, rows = h;
            free(cells);
            cells = malloc(sizeof(bg_cell) * (size_t)cols * (size_t)rows);
            bg_rain_resize(rain, cols, rows);
        }
        bg_rain_advance(rain, 1.0 / 24.0, 3);
        bg_rain_paint(rain, THEME_BG, color, 10, cells);
        printf("\x1b[H");
        for (y = 0; y < rows; y++) {
            const char *line = y < (int)SAMPLE_N ? SAMPLE[y] : "";
            int from, to, len = (int)strlen(line);
            bg_line_span(line, (size_t)len, 4, &from, &to);
            for (x = 0; x < cols; x++) {
                if (x >= from && x < to) {
                    /* The editor's own text on its theme background (the
                     * sample is ASCII, so column x is byte x). */
                    colors(THEME_FG, THEME_BG);
                    putchar(x < len ? line[x] : ' ');
                } else {
                    const bg_cell *c = &cells[y * cols + x];
                    colors(c->fg, c->bg);
                    put_utf8(c->ch);
                }
            }
            if (y + 1 < rows)
                printf("\r\n");
        }
        fflush(stdout);
        nanosleep(&frame, NULL);
    }
    printf("\x1b[0m\x1b[?25h\x1b[?1049l");
    fflush(stdout);
    bg_rain_free(rain);
    free(cells);
    return 0;
}

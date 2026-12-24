// bgcore.hpp: the Digital Rain background (and Rainbow Rain) for text editors.
//
// A header-only C++17 core using only the standard library. It never draws:
// each frame it fills one Cell per screen position with what goes *behind*
// the editor's text. The line rule (line_span / solid_span) says which cells
// the editor keeps for its own text on the theme background.
//
// Everything follows ../SPEC.md (section names in the comments match). Build
// with -ffp-contract=off so results match the golden frames bit for bit.
//
//     bgcore::Rain rain(seed);
//     rain.resize(cols, rows);
//     if (rain.advance(dt, speed)) rain.paint(theme_bg, bgcore::RAIN_DEFAULT, intensity, cells);
//
// INTEGRATING INTO AN EDITOR: what your editor has to give this core
//
//  1. Drawing one cell. A way to put a character with a 24-bit foreground
//     and background at screen position (x, y), after the editor has drawn
//     its own text (or underneath it). Truecolor terminal needed; without
//     it, map the colours to the nearest of 256 yourself.
//  2. The theme background, as 0xRRGGBB. The rain's cells always carry it
//     as their background; if the theme has none (a see-through terminal),
//     pass 0 and draw the cells with no background at all.
//  3. A timer, about 24 times a second, that calls rain.advance(dt, speed)
//     with dt = seconds since the last call, then rain.paint, then asks the
//     editor to redraw. rain.advance returns false when nothing moved.
//  4. For each visible row, the text of the buffer line shown there (or
//     nothing for rows past the end of the file), the tab width and the
//     horizontal scroll. line_span turns a line into the columns the
//     editor keeps for its text; everything else is background.
//  5. A rain colour: 0xRRGGBB (one of RAIN_PALETTE or any other), or
//     RAIN_RAINBOW for Rainbow Rain.
//
// THE FRAME, in short
//
//     rain.resize(screen_cols, screen_rows)   on start and on every resize
//     rain.advance(dt, speed); rain.paint(...)   fills cells[y * cols + x]
//     for each visible row y of each window:
//         from, to = line_span(line, tab_width) minus horizontal scroll
//         for each text column x outside [from, to):
//             if the editor left that cell blank on the theme background:
//                 draw cells[screen_y * cols + screen_x]
//
// The cell grid covers the whole screen, so the rain runs on across split
// windows: index it by screen position, not window position. Only paint
// cells the editor left plain, so the cursor line, selections and
// diagnostics keep their own look. Speed and intensity are levels 1..10.
// Working examples for real editors are in examples/ (see its READMEs).
#pragma once

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <string_view>
#include <vector>

namespace bgcore {

// One screen cell: a Unicode code point and two 0xRRGGBB colours.
struct Cell {
    uint32_t ch = ' ';
    uint32_t fg = 0;
    uint32_t bg = 0;
};

inline constexpr int LEVELS = 10;
inline constexpr std::array<double, LEVELS> STRENGTH{0.05, 0.09, 0.14, 0.20, 0.27, 0.35, 0.45, 0.57, 0.75, 1.0};

namespace detail {
inline int level_index(int level) { return std::clamp(level, 1, LEVELS) - 1; }
// The spec's round: only used on non-negative values.
inline double round_half_up(double v) { return std::floor(v + 0.5); }
}  // namespace detail

// Intensity 1..10 as a blend strength.
inline double strength(int level) { return STRENGTH[detail::level_index(level)]; }

// Blend two 0xRRGGBB colours; t is clamped to 0..1.
inline uint32_t mix(uint32_t a, uint32_t b, double t) {
    t = std::clamp(t, 0.0, 1.0);
    uint32_t out = 0;
    for (int shift = 16; shift >= 0; shift -= 8) {
        double x = (a >> shift) & 0xff, y = (b >> shift) & 0xff;
        out |= static_cast<uint32_t>(detail::round_half_up(x + (y - x) * t)) << shift;
    }
    return out;
}

// The one random source: integer-only, every value below 2^53 (so Lua,
// with only doubles, gets the same bits). seed < 2^31, a < 2^40, b < 2^30.
inline double hash01(uint64_t seed, uint64_t a, uint64_t b) {
    constexpr uint64_t P = 67108859;
    auto mixh = [](uint64_t h) {
        h %= P;
        h = (h * h + 11) % P;
        h = (h * 40503 + h / 4093 + 7) % P;
        h = (h * h + 23) % P;
        return h;
    };
    return static_cast<double>(mixh(mixh(mixh(seed) + a) + b * 977 + 1)) / static_cast<double>(P);
}

// ================================================================ digital rain

inline constexpr uint32_t RAIN_DEFAULT = 0x00ff00;
inline constexpr uint32_t RAIN_RAINBOW = 0x01000000;  // a mode, not a colour

// The 36 Rain Color swatches, row by row (light to dark, 9 hues a row).
inline constexpr std::array<uint32_t, 36> RAIN_PALETTE{
    0xffffff, 0xff9a9a, 0xffc48a, 0xfff08a, 0xa6ffb0, 0x9af6ff, 0x9abaff, 0xd2a6ff, 0xffa6e0,
    0xc0c0c0, 0xff3b3b, 0xff8c1a, 0xffe01a, 0x39ff14, 0x1af0ff, 0x3b7bff, 0xa64dff, 0xff4dc4,
    0x8a8a8a, 0xd62020, 0xd96d00, 0xd4b400, 0x1fbf3a, 0x00b8c4, 0x1f5ad6, 0x7a2fd6, 0xd62f9a,
    0x555555, 0x8f1414, 0x914800, 0x8c7700, 0x137a25, 0x00757d, 0x143a8f, 0x4f1d8f, 0x8f1f66,
};

class Rain {
public:
    explicit Rain(uint32_t seed) : seed_(seed & 0x7fffffffu) {}

    int cols() const { return cols_; }
    int rows() const { return rows_; }

    // Keeps what overlaps; new columns wait for their first stream.
    void resize(int cols, int rows) {
        cols = std::max(cols, 0);
        rows = std::max(rows, 0);
        std::vector<Glyph> cells(static_cast<size_t>(cols) * rows);
        for (int y = 0; y < std::min(rows, rows_); y++)
            for (int x = 0; x < std::min(cols, cols_); x++) cells[y * cols + x] = cells_[y * cols_ + x];
        std::vector<int> drops(cols);
        std::vector<uint8_t> hues(cols);
        // Columns in order, so the random stream is used the same everywhere.
        for (int x = 0; x < cols; x++) {
            drops[x] = x < cols_ && drops_[x] < rows_ ? drops_[x] : rows;
            hues[x] = x < cols_ ? hues_[x] : static_cast<uint8_t>(x % 36);
        }
        cells_ = std::move(cells);
        drops_ = std::move(drops);
        hues_ = std::move(hues);
        cols_ = cols;
        rows_ = rows;
    }

    // dt: wall seconds since the last call. True when the rain moved.
    bool advance(double dt, int speed_level) {
        static constexpr std::array<double, LEVELS> SPEED{0.10, 0.15, 0.225, 0.30, 0.40, 0.55, 0.70, 0.90, 1.15, 1.55};
        rained_ += std::min(dt, 0.25);
        acc_ += std::min(dt, 0.25) * SPEED[detail::level_index(speed_level)] * 24.0;
        int n = 0;
        while (acc_ >= 1.0 && n < 8) {
            step();
            acc_ -= 1.0;
            n++;
        }
        acc_ = std::min(acc_, 1.0);
        return n > 0;
    }

    // Fills out (cols * rows, row by row). color: 0xRRGGBB or RAIN_RAINBOW.
    void paint(uint32_t base, uint32_t color, int intensity_level, std::vector<Cell>& out) const {
        const auto& t = tables();
        out.assign(cells_.size(), Cell{' ', base, base});
        double s = strength(intensity_level);
        // The fade is shown in steps of k (fainter settings need fewer
        // shades), so a glyph changes colour only every k steps.
        int k = static_cast<int>(std::clamp(detail::round_half_up(3.0 / std::sqrt(std::max(s, 0.01))), 3.0, 8.0));
        for (size_t i = 0; i < cells_.size(); i++) {
            const Glyph& g = cells_[i];
            if (g.age < 0) continue;
            // Rainbow Rain: the colour of the stream that left the glyph.
            uint32_t c = color == RAIN_RAINBOW ? RAIN_PALETTE[g.hue % 36] : color;
            if (g.age == 0) c = mix(c, 0xffffff, 0.5);  // the head is brighter
            double a = t.fade[(g.age / k) * k] * s;
            if (a < 0.03) continue;
            out[i] = Cell{g.ch, mix(base, c, a), base};
        }
    }

private:
    static constexpr int SLOTS = 3000;
    static constexpr int GONE = 77;  // 0.95^77 < 2%: faded away

    struct Glyph {
        uint32_t ch = ' ';
        int16_t age = -1;  // -1: empty
        uint8_t hue = 0;
    };

    struct Tables {
        std::array<uint32_t, SLOTS> pick{};
        std::array<double, GONE + 1> fade{};
    };

    // The characters, 71 in all, each one cell wide:
    //   katakana (46): ｦ ｰ ｱ ｲ ｳ ｴ ｵ ｶ ｷ ｸ ｹ ｺ ｻ ｼ ｽ ｾ ｿ ﾀ ﾁ ﾂ ﾃ ﾄ ﾅ ﾆ
    //                  ﾇ ﾈ ﾉ ﾊ ﾋ ﾌ ﾍ ﾎ ﾏ ﾐ ﾑ ﾒ ﾓ ﾔ ﾕ ﾖ ﾗ ﾘ ﾙ ﾚ ﾜ ﾝ
    //     (U+FF66, then U+FF70 to U+FF9D except U+FF9B ﾛ, which reads as a box)
    //   digits (12):   0 1 2 3 4 5 6 7 8 9 Ƨ Ɛ
    //   symbols (13):  + - * : = " . < > | ¦ ^ _
    // The pick table (95% katakana, 3 1/3% digits, 1 2/3% symbols) and
    // FADE[n] = 0.95^n by repeated multiplication.
    static const Tables& tables() {
        static const Tables t = [] {
            Tables t;
            std::array<uint32_t, 46> kana{};
            kana[0] = 0xFF66;  // ｦ, then ｰ and ｱ to ﾝ, without ﾛ (it reads as a box)
            for (uint32_t i = 0, k = 1; i < 46; i++)
                if (0xFF70 + i != 0xFF9B) kana[k++] = 0xFF70 + i;
            const uint32_t digits[12] = {'0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 0x01A7, 0x0190};
            const uint32_t symbols[13] = {'+', '-', '*', ':', '=', '"', '.', '<', '>', '|', 0x00A6, '^', '_'};
            int n = 0;
            for (int i = 0; i < 2850; i++) t.pick[n++] = kana[i % 46];
            for (int i = 0; i < 100; i++) t.pick[n++] = digits[i % 12];
            for (int i = 0; i < 50; i++) t.pick[n++] = symbols[i % 13];
            t.fade[0] = 1.0;
            for (int i = 1; i <= GONE; i++) t.fade[i] = t.fade[i - 1] * 0.95;
            return t;
        }();
        return t;
    }

    double rand() { return hash01(seed_, counter_++, 7); }
    int below(int k) { return static_cast<int>(std::floor(rand() * k)); }

    // Where a new stream starts: the top at first, later anywhere.
    int entry_row() {
        if (rained_ < 7.5) return 0;
        int above = rows_ / 2;
        return below(rows_ + above) - above;
    }

    void step() {
        // 1. Everything fades; glyphs past 2% are gone.
        for (Glyph& g : cells_)
            if (g.age >= 0 && ++g.age >= GONE) g.age = -1;
        // 2. Every drop lands a glyph and moves down; one past the bottom may
        // start again.
        for (int x = 0; x < cols_; x++) {
            int d = drops_[x];
            if (d >= 0 && d < rows_) cells_[d * cols_ + x] = Glyph{tables().pick[below(SLOTS)], 0, hues_[x]};
            if (d >= rows_ && rand() > 0.975) {
                drops_[x] = entry_row();
                next_hue(x);
            } else {
                drops_[x] = d + 1;
            }
        }
    }

    // A new stream in column x: the next colour neither neighbour is using.
    void next_hue(int x) {
        int left = x > 0 ? hues_[x - 1] : -1;
        int right = x + 1 < cols_ ? hues_[x + 1] : -1;
        int h = hues_[x];
        do h = (h + 1) % 36;
        while (h == left || h == right);
        hues_[x] = static_cast<uint8_t>(h);
    }

    uint64_t seed_, counter_ = 0;
    int cols_ = 0, rows_ = 0;
    std::vector<int> drops_;
    std::vector<Glyph> cells_;
    std::vector<uint8_t> hues_;
    double acc_ = 0.0, rained_ = 0.0;
};

// ================================================================ line rule

// The solid (theme background) span of a line in display columns, given the
// column of its first visible character and the column just after its last.
// Background shows outside [from, to).
struct Span {
    int from = 0, to = 0;
};

inline Span solid_span(int first, int end) { return Span{std::max(first - 3, 0), end + 3}; }

// Display width under the spec's simple rule (East Asian wide = 2).
inline int char_width(uint32_t c) {
    static constexpr uint32_t WIDE[][2] = {
        {0x1100, 0x115F}, {0x2E80, 0x303E}, {0x3041, 0x33FF}, {0x3400, 0x4DBF}, {0x4E00, 0x9FFF},
        {0xA000, 0xA4CF}, {0xAC00, 0xD7A3}, {0xF900, 0xFAFF}, {0xFE30, 0xFE4F}, {0xFF00, 0xFF60},
        {0xFFE0, 0xFFE6}, {0x1F300, 0x1F64F}, {0x1F900, 0x1F9FF}, {0x20000, 0x3FFFD},
    };
    for (const auto& r : WIDE)
        if (c >= r[0] && c <= r[1]) return 2;
    return 1;
}

// Measures a UTF-8 line (tabs to multiples of tab_width) and gives its solid
// span. A blank line gives an empty span: all background.
inline Span line_span(std::string_view line, int tab_width) {
    tab_width = std::max(tab_width, 1);
    int col = 0, first = -1, end = 0;
    size_t i = 0;
    while (i < line.size()) {
        auto b = static_cast<unsigned char>(line[i]);
        int extra = b >= 0xF0 ? 3 : b >= 0xE0 ? 2 : b >= 0xC0 ? 1 : 0;
        uint32_t c = extra == 3 ? (b & 0x07u) : extra == 2 ? (b & 0x0Fu) : extra == 1 ? (b & 0x1Fu) : b;
        bool ok = i + extra < line.size();
        for (int k = 1; ok && k <= extra; k++) {
            auto cb = static_cast<unsigned char>(line[i + k]);
            if ((cb & 0xC0) != 0x80) ok = false;
            else c = (c << 6) | (cb & 0x3Fu);
        }
        if (!ok) c = b, extra = 0;  // a bad byte counts as one code point
        i += 1 + extra;
        int w = c == '\t' ? tab_width - col % tab_width : char_width(c);
        if (c != ' ' && c != '\t') {
            if (first < 0) first = col;
            end = col + w;
        }
        col += w;
    }
    return first < 0 ? Span{} : solid_span(first, end);
}

}  // namespace bgcore

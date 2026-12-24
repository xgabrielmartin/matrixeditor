// bgcore.js: the Digital Rain background (and Rainbow Rain) for text editors.
//
// Copyright (c) 2026 Helsing. MIT license (see ../LICENSE).
//
// Plain JavaScript (ES2017), no dependencies: it runs in Node, in a browser
// page and inside VS Code's window. Load it with require("./bgcore.js") in
// Node, or as a <script>, which defines the global `bgcore`. It never draws:
// each frame it fills three flat arrays (glyph code point, fg, bg; 0-based,
// row by row) with what goes *behind* the editor's text. The line rule
// (lineSpan / solidSpan) says which cells the editor keeps for its own text.
//
// Everything follows ../SPEC.md; section names in the comments match.
//
//   const bg = require("./bgcore.js");
//   const rain = new bg.Rain(seed);
//   rain.resize(cols, rows);
//   const out = bg.newFrame();
//   if (rain.advance(dt, speed)) rain.paint(themeBg, bg.RAIN_DEFAULT, intensity, out);
//   // out.ch[i], out.fg[i], out.bg[i] for i = y * cols + x
//
// INTEGRATING INTO AN EDITOR: what your editor has to give this core
//
//  1. Drawing one cell. A way to put a character with a 24-bit foreground
//     and background at a cell position (x, y), behind or after the
//     editor's own text, in a font with the half-width katakana.
//  2. The theme background, as 0xRRGGBB: the trails fade into it.
//  3. A timer, about 24 times a second, that calls rain.advance(dt, speed)
//     with dt = seconds since the last call, then rain.paint, then redraws.
//     rain.advance returns false when nothing moved.
//  4. For each visible row, where the text shown there starts and ends in
//     columns (or the line's text, the tab width and the sideways scroll,
//     for lineSpan). Everything outside that, less a 3-cell margin, is
//     background.
//
// The characters, 71 in all, each one cell wide:
//   katakana (46): ｦ ｰ ｱ ｲ ｳ ｴ ｵ ｶ ｷ ｸ ｹ ｺ ｻ ｼ ｽ ｾ ｿ ﾀ ﾁ ﾂ ﾃ ﾄ ﾅ ﾆ
//                  ﾇ ﾈ ﾉ ﾊ ﾋ ﾌ ﾍ ﾎ ﾏ ﾐ ﾑ ﾒ ﾓ ﾔ ﾕ ﾖ ﾗ ﾘ ﾙ ﾚ ﾜ ﾝ
//     (U+FF66, then U+FF70 to U+FF9D except U+FF9B, which reads as a box)
//   digits (12):   0 1 2 3 4 5 6 7 8 9 Ƨ Ɛ
//   symbols (13):  + - * : = " . < > | ¦ ^ _
//
// Speed and intensity are levels 1..10. The working example for a real
// editor is in examples/vscode.

(function (root, factory) {
  const M = factory();
  if (typeof module === "object" && module.exports) module.exports = M;
  else root.bgcore = M;
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";
  const floor = Math.floor, sqrt = Math.sqrt, min = Math.min, max = Math.max;

  const M = {};
  M.LEVELS = 10;
  const STRENGTH = [0.05, 0.09, 0.14, 0.20, 0.27, 0.35, 0.45, 0.57, 0.75, 1.0];

  // ============================================================== helpers

  function levelIndex(level) {
    level = floor(level);
    return level < 1 ? 0 : level > 10 ? 9 : level - 1;
  }
  function clamp(v, lo, hi) { return v < lo ? lo : v > hi ? hi : v; }
  // The spec's round: only ever used on non-negative values.
  function round(v) { return floor(v + 0.5); }

  /** Intensity 1..10 as a blend strength 0.05..1. */
  M.strength = function (level) { return STRENGTH[levelIndex(level)]; };

  /** Blend two 0xRRGGBB colours; t is clamped to 0..1. */
  function mix(a, b, t) {
    t = clamp(t, 0, 1);
    let out = 0;
    for (const unit of [65536, 256, 1]) {
      const x = floor(a / unit) % 256, y = floor(b / unit) % 256;
      out += round(x + (y - x) * t) * unit;
    }
    return out;
  }
  M.mix = mix;

  // hash01: integer-only maths on doubles below 2^53, so every language gets
  // the same bits. JavaScript's % on numbers is an exact fmod.
  const P = 67108859;
  function hmix(h) {
    h = h % P;
    h = (h * h + 11) % P;
    h = (h * 40503 + floor(h / 4093) + 7) % P;
    h = (h * h + 23) % P;
    return h;
  }
  /** The one random source: a stateless hash of three non-negative integers
   *  to [0, 1). seed < 2^31, a < 2^40, b < 2^30. */
  function hash01(seed, a, b) { return hmix(hmix(hmix(seed) + a) + b * 977 + 1) / P; }
  M.hash01 = hash01;

  /** A frame to paint into: three flat arrays, one entry per cell. */
  M.newFrame = function () { return { ch: [], fg: [], bg: [] }; };

  // ============================================================== digital rain

  M.RAIN_DEFAULT = 0x00ff00;
  M.RAIN_RAINBOW = 0x01000000; // Rainbow Rain: a mode, not a colour

  // The 36 Rain Color swatches, row by row (light to dark, 9 hues a row).
  const PALETTE = M.RAIN_PALETTE = [
    0xffffff, 0xff9a9a, 0xffc48a, 0xfff08a, 0xa6ffb0, 0x9af6ff, 0x9abaff, 0xd2a6ff, 0xffa6e0,
    0xc0c0c0, 0xff3b3b, 0xff8c1a, 0xffe01a, 0x39ff14, 0x1af0ff, 0x3b7bff, 0xa64dff, 0xff4dc4,
    0x8a8a8a, 0xd62020, 0xd96d00, 0xd4b400, 0x1fbf3a, 0x00b8c4, 0x1f5ad6, 0x7a2fd6, 0xd62f9a,
    0x555555, 0x8f1414, 0x914800, 0x8c7700, 0x137a25, 0x00757d, 0x143a8f, 0x4f1d8f, 0x8f1f66,
  ];

  const SPEED_RAIN = [0.10, 0.15, 0.225, 0.30, 0.40, 0.55, 0.70, 0.90, 1.15, 1.55];
  const SLOTS = 3000, GONE = 77; // 0.95^77 < 2%: the glyph has faded away

  // The pick table (95% katakana, 3 1/3% digits, 1 2/3% symbols).
  const PICK = [];
  {
    const kana = [0xFF66]; // ｦ, then ｰ and ｱ to ﾝ, without U+FF9B (it reads as a box)
    for (let c = 0xFF70; c <= 0xFF9D; c++) if (c !== 0xFF9B) kana.push(c);
    const digits = [48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 0x01A7, 0x0190]; // 0-9 Ƨ Ɛ
    const symbols = [43, 45, 42, 58, 61, 34, 46, 60, 62, 124, 0x00A6, 94, 95]; // + - * : = " . < > | ¦ ^ _
    for (let i = 0; i < 2850; i++) PICK.push(kana[i % 46]);
    for (let i = 0; i < 100; i++) PICK.push(digits[i % 12]);
    for (let i = 0; i < 50; i++) PICK.push(symbols[i % 13]);
  }

  // FADE[n] = 0.95^n by repeated multiplication.
  const FADE = [1.0];
  for (let n = 1; n <= GONE; n++) FADE[n] = FADE[n - 1] * 0.95;

  class Rain {
    /** A new rain (0 x 0 until resized). */
    constructor(seed) {
      this.seed = floor(seed) % 2147483648;
      this.counter = 0;
      this.cols = 0; this.rows = 0;
      this.drops = []; this.hues = [];
      // Cells in flat arrays; age -1 is empty.
      this.ch = []; this.age = []; this.hue = [];
      this.acc = 0; this.rained = 0;
    }

    // The random stream: hash01(seed, n, 7) for n = 0, 1, 2, ...
    rand() { return hash01(this.seed, this.counter++, 7); }
    below(k) { return floor(this.rand() * k); }

    /** Keeps what overlaps; new columns wait for their first stream. */
    resize(cols, rows) {
      cols = max(floor(cols), 0); rows = max(floor(rows), 0);
      const ch = new Array(cols * rows).fill(32), age = new Array(cols * rows).fill(-1);
      const hue = new Array(cols * rows).fill(0);
      for (let y = 0; y < min(rows, this.rows); y++) {
        for (let x = 0; x < min(cols, this.cols); x++) {
          const to = y * cols + x, from = y * this.cols + x;
          ch[to] = this.ch[from]; age[to] = this.age[from]; hue[to] = this.hue[from];
        }
      }
      // Columns in order, so the random stream is used the same everywhere.
      const drops = [], hues = [];
      for (let x = 0; x < cols; x++) {
        if (x < this.cols) { drops[x] = this.drops[x] < this.rows ? this.drops[x] : rows; hues[x] = this.hues[x]; }
        else { drops[x] = rows; hues[x] = x % 36; }
      }
      this.ch = ch; this.age = age; this.hue = hue;
      this.drops = drops; this.hues = hues;
      this.cols = cols; this.rows = rows;
    }

    // A new stream in column x: the next colour neither neighbour uses.
    nextHue(x) {
      const left = x > 0 ? this.hues[x - 1] : -1;
      const right = x < this.cols - 1 ? this.hues[x + 1] : -1;
      let h = this.hues[x];
      do { h = (h + 1) % 36; } while (h === left || h === right);
      this.hues[x] = h;
    }

    // Where a new stream starts: the top at first, later anywhere.
    entryRow() {
      if (this.rained < 7.5) return 0;
      const above = floor(this.rows / 2);
      return this.below(this.rows + above) - above;
    }

    step() {
      const age = this.age, cols = this.cols, rows = this.rows;
      // 1. Everything fades; glyphs past 2% are gone.
      for (let i = 0; i < cols * rows; i++) {
        let a = age[i];
        if (a >= 0) { a++; age[i] = a >= GONE ? -1 : a; }
      }
      // 2. Every drop lands a glyph and moves down; one past the bottom may
      // start again.
      for (let x = 0; x < cols; x++) {
        const d = this.drops[x];
        if (d >= 0 && d < rows) {
          const i = d * cols + x;
          this.ch[i] = PICK[this.below(SLOTS)]; age[i] = 0; this.hue[i] = this.hues[x];
        }
        if (d >= rows && this.rand() > 0.975) {
          this.drops[x] = this.entryRow();
          this.nextHue(x);
        } else this.drops[x] = d + 1;
      }
    }

    /** dt: wall seconds since the last call. Returns true when the rain moved. */
    advance(dt, speedLevel) {
      this.rained += min(dt, 0.25);
      this.acc += min(dt, 0.25) * SPEED_RAIN[levelIndex(speedLevel)] * 24;
      let n = 0;
      while (this.acc >= 1 && n < 8) { this.step(); this.acc -= 1; n++; }
      this.acc = min(this.acc, 1);
      return n > 0;
    }

    /** Fills out (from newFrame). color: 0xRRGGBB or RAIN_RAINBOW. */
    paint(base, color, intensityLevel, out) {
      const s = M.strength(intensityLevel);
      // The fade is shown in steps of k (fainter settings need fewer shades),
      // so a glyph changes colour only every k steps.
      const k = clamp(round(3 / sqrt(max(s, 0.01))), 3, 8);
      const och = out.ch, ofg = out.fg, obg = out.bg, n = this.cols * this.rows;
      for (let i = 0; i < n; i++) {
        const a = this.age[i];
        och[i] = 32; ofg[i] = base; obg[i] = base;
        if (a >= 0) {
          // Rainbow Rain: the colour of the stream that left the glyph.
          let c = color === M.RAIN_RAINBOW ? PALETTE[this.hue[i] % 36] : color;
          if (a === 0) c = mix(c, 0xffffff, 0.5); // the head is brighter
          const v = FADE[floor(a / k) * k] * s;
          if (v >= 0.03) { och[i] = this.ch[i]; ofg[i] = mix(base, c, v); }
        }
      }
      och.length = ofg.length = obg.length = n;
    }
  }
  M.Rain = Rain;

  // ============================================================== line rule

  /** The solid (theme background) span of a line in display columns, given
   *  the column of its first visible character and the column just after
   *  its last. Background shows outside [from, to). Returns [from, to]. */
  M.solidSpan = function (first, lastEnd) { return [max(first - 3, 0), lastEnd + 3]; };

  const WIDE = [
    [0x1100, 0x115F], [0x2E80, 0x303E], [0x3041, 0x33FF], [0x3400, 0x4DBF], [0x4E00, 0x9FFF],
    [0xA000, 0xA4CF], [0xAC00, 0xD7A3], [0xF900, 0xFAFF], [0xFE30, 0xFE4F], [0xFF00, 0xFF60],
    [0xFFE0, 0xFFE6], [0x1F300, 0x1F64F], [0x1F900, 0x1F9FF], [0x20000, 0x3FFFD],
  ];

  /** Display width of one code point under the spec's simple rule (not tabs). */
  M.charWidth = function (c) {
    for (const r of WIDE) if (c >= r[0] && c <= r[1]) return 2;
    return 1;
  };

  /** Measures a line (a JS string; tabs to multiples of tabWidth) and gives
   *  its solid span [from, to]. A blank line gives [0, 0]: all background. */
  M.lineSpan = function (line, tabWidth) {
    tabWidth = max(tabWidth || 4, 1);
    let col = 0, first = -1, lastEnd = 0;
    for (const ch of line) {
      const c = ch.codePointAt(0);
      const w = c === 9 ? tabWidth - col % tabWidth : M.charWidth(c);
      if (c !== 32 && c !== 9) {
        if (first < 0) first = col;
        lastEnd = col + w;
      }
      col += w;
    }
    return first < 0 ? [0, 0] : M.solidSpan(first, lastEnd);
  };

  return M;
});

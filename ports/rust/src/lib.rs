#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: u32,
    pub bg: u32,
}

pub const LEVELS: u8 = 10;
const STRENGTH: [f64; 10] = [0.05, 0.09, 0.14, 0.20, 0.27, 0.35, 0.45, 0.57, 0.75, 1.0];

fn level_index(level: u8) -> usize {
    usize::from(level.clamp(1, LEVELS) - 1)
}

fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

pub fn strength(level: u8) -> f64 {
    STRENGTH[level_index(level)]
}

pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| {
        let (x, y) = (f64::from((a >> shift) & 0xff), f64::from((b >> shift) & 0xff));
        (round(x + (y - x) * t) as u32) << shift
    };
    ch(16) | ch(8) | ch(0)
}

pub fn hash01(seed: u64, a: u64, b: u64) -> f64 {
    const P: u64 = 67_108_859;
    let mix = |h: u64| {
        let h = h % P;
        let h = (h * h + 11) % P;
        let h = (h * 40503 + h / 4093 + 7) % P;
        (h * h + 23) % P
    };
    mix(mix(mix(seed) + a) + b * 977 + 1) as f64 / P as f64
}

pub const RAIN_DEFAULT: u32 = 0x00ff00;
pub const RAIN_RAINBOW: u32 = 0x0100_0000;

pub const RAIN_PALETTE: [u32; 36] = [
    0xffffff, 0xff9a9a, 0xffc48a, 0xfff08a, 0xa6ffb0, 0x9af6ff, 0x9abaff, 0xd2a6ff, 0xffa6e0,
    0xc0c0c0, 0xff3b3b, 0xff8c1a, 0xffe01a, 0x39ff14, 0x1af0ff, 0x3b7bff, 0xa64dff, 0xff4dc4,
    0x8a8a8a, 0xd62020, 0xd96d00, 0xd4b400, 0x1fbf3a, 0x00b8c4, 0x1f5ad6, 0x7a2fd6, 0xd62f9a,
    0x555555, 0x8f1414, 0x914800, 0x8c7700, 0x137a25, 0x00757d, 0x143a8f, 0x4f1d8f, 0x8f1f66,
];

const SPEED_RAIN: [f64; 10] = [0.10, 0.15, 0.225, 0.30, 0.40, 0.55, 0.70, 0.90, 1.15, 1.55];
const SLOTS: usize = 3000;
const GONE: i16 = 77;

fn pick_table() -> Vec<char> {
    let kana: Vec<char> = std::iter::once(0xFF66).chain(0xFF70..=0xFF9D).filter(|&c| c != 0xFF9B).filter_map(char::from_u32).collect();
    let digits: Vec<char> = "0123456789ƧƐ".chars().collect();
    let symbols: Vec<char> = "+-*:=\".<>|¦^_".chars().collect();
    let mut v = Vec::with_capacity(SLOTS);
    v.extend((0..2850).map(|i| kana[i % kana.len()]));
    v.extend((0..100).map(|i| digits[i % digits.len()]));
    v.extend((0..50).map(|i| symbols[i % symbols.len()]));
    v
}

#[derive(Clone, Copy)]
struct Glyph {
    ch: char,
    age: i16,
    hue: u8,
}

const EMPTY: Glyph = Glyph { ch: ' ', age: -1, hue: 0 };

pub struct Rain {
    seed: u64,
    counter: u64,
    cols: usize,
    rows: usize,
    drops: Vec<i64>,
    cells: Vec<Glyph>,
    hues: Vec<u8>,
    acc: f64,
    rained: f64,
    pick: Vec<char>,
    fade: Vec<f64>,
}

impl Rain {
    pub fn new(seed: u32) -> Rain {
        let mut fade = vec![1.0f64];
        for n in 1..=GONE as usize {
            fade.push(fade[n - 1] * 0.95);
        }
        Rain {
            seed: u64::from(seed & 0x7fff_ffff),
            counter: 0,
            cols: 0,
            rows: 0,
            drops: Vec::new(),
            cells: Vec::new(),
            hues: Vec::new(),
            acc: 0.0,
            rained: 0.0,
            pick: pick_table(),
            fade,
        }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.cols, self.rows)
    }

    fn rand(&mut self) -> f64 {
        let v = hash01(self.seed, self.counter, 7);
        self.counter += 1;
        v
    }

    fn below(&mut self, k: usize) -> usize {
        (self.rand() * k as f64).floor() as usize
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        let mut cells = vec![EMPTY; cols * rows];
        for y in 0..rows.min(self.rows) {
            for x in 0..cols.min(self.cols) {
                cells[y * cols + x] = self.cells[y * self.cols + x];
            }
        }
        let mut drops = Vec::with_capacity(cols);
        let mut hues = Vec::with_capacity(cols);
        for x in 0..cols {
            if x < self.cols {
                drops.push(if self.drops[x] < self.rows as i64 { self.drops[x] } else { rows as i64 });
                hues.push(self.hues[x]);
            } else {
                drops.push(rows as i64);
                hues.push((x % 36) as u8);
            }
        }
        self.cells = cells;
        self.drops = drops;
        self.hues = hues;
        self.cols = cols;
        self.rows = rows;
    }

    fn next_hue(&mut self, x: usize) {
        let left = x.checked_sub(1).map(|j| self.hues[j]);
        let right = self.hues.get(x + 1).copied();
        let mut h = self.hues[x];
        loop {
            h = (h + 1) % 36;
            if Some(h) != left && Some(h) != right {
                break;
            }
        }
        self.hues[x] = h;
    }

    fn entry_row(&mut self) -> i64 {
        if self.rained < 7.5 {
            return 0;
        }
        let above = self.rows / 2;
        self.below(self.rows + above) as i64 - above as i64
    }

    fn step(&mut self) {
        for g in &mut self.cells {
            if g.age >= 0 {
                g.age += 1;
                if g.age >= GONE {
                    g.age = -1;
                }
            }
        }
        let rows = self.rows as i64;
        for x in 0..self.cols {
            let d = self.drops[x];
            if (0..rows).contains(&d) {
                let slot = self.below(SLOTS);
                let ch = self.pick[slot];
                self.cells[d as usize * self.cols + x] = Glyph { ch, age: 0, hue: self.hues[x] };
            }
            if d >= rows && self.rand() > 0.975 {
                self.drops[x] = self.entry_row();
                self.next_hue(x);
            } else {
                self.drops[x] = d + 1;
            }
        }
    }

    pub fn advance(&mut self, dt: f64, speed_level: u8) -> bool {
        self.rained += dt.min(0.25);
        self.acc += dt.min(0.25) * SPEED_RAIN[level_index(speed_level)] * 24.0;
        let mut n = 0;
        while self.acc >= 1.0 && n < 8 {
            self.step();
            self.acc -= 1.0;
            n += 1;
        }
        self.acc = self.acc.min(1.0);
        n > 0
    }

    pub fn paint(&self, base: u32, color: u32, intensity_level: u8, out: &mut Vec<Cell>) {
        let s = strength(intensity_level);
        let k = round(3.0 / s.max(0.01).sqrt()).clamp(3.0, 8.0) as usize;
        out.clear();
        out.extend(self.cells.iter().map(|g| {
            let empty = Cell { ch: ' ', fg: base, bg: base };
            if g.age < 0 {
                return empty;
            }
            let mut c = if color == RAIN_RAINBOW { RAIN_PALETTE[usize::from(g.hue) % 36] } else { color };
            if g.age == 0 {
                c = mix(c, 0xffffff, 0.5);
            }
            let age = g.age as usize;
            let a = self.fade[age / k * k] * s;
            if a < 0.03 {
                return empty;
            }
            Cell { ch: g.ch, fg: mix(base, c, a), bg: base }
        }));
    }
}

pub fn solid_span(first: usize, end: usize) -> (usize, usize) {
    (first.saturating_sub(3), end + 3)
}

pub fn char_width(c: char) -> usize {
    const WIDE: [(u32, u32); 14] = [
        (0x1100, 0x115F),
        (0x2E80, 0x303E),
        (0x3041, 0x33FF),
        (0x3400, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xA000, 0xA4CF),
        (0xAC00, 0xD7A3),
        (0xF900, 0xFAFF),
        (0xFE30, 0xFE4F),
        (0xFF00, 0xFF60),
        (0xFFE0, 0xFFE6),
        (0x1F300, 0x1F64F),
        (0x1F900, 0x1F9FF),
        (0x20000, 0x3FFFD),
    ];
    let c = c as u32;
    if WIDE.iter().any(|&(lo, hi)| (lo..=hi).contains(&c)) {
        2
    } else {
        1
    }
}

pub fn line_span(line: &str, tab_width: usize) -> (usize, usize) {
    let tab_width = tab_width.max(1);
    let (mut col, mut first, mut end) = (0, None, 0);
    for c in line.chars() {
        let w = if c == '\t' { tab_width - col % tab_width } else { char_width(c) };
        if c != ' ' && c != '\t' {
            first.get_or_insert(col);
            end = col + w;
        }
        col += w;
    }
    first.map_or((0, 0), |first| solid_span(first, end))
}

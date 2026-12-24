use std::time::Duration;

pub(crate) const FRAME: Duration = Duration::from_micros(1_000_000 / 24);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Off,
    Matrix,
}

pub(crate) const KINDS_COUNT: usize = 2;

impl Kind {
    pub(crate) fn all() -> impl Iterator<Item = Kind> {
        [Kind::Off, Kind::Matrix].into_iter()
    }
    pub(crate) fn key(self) -> &'static str {
        match self {
            Kind::Off => "off",
            Kind::Matrix => "matrix",
        }
    }
    pub(crate) fn parse(s: &str) -> Option<Kind> {
        match s {
            "off" => Some(Kind::Off),
            "digital rain" | "digital_rain" | "matrix" => Some(Kind::Matrix),
            _ => None,
        }
    }
    pub(crate) fn next(self) -> Kind {
        Kind::all().skip_while(|&k| k != self).nth(1).unwrap_or(Kind::Off)
    }
    pub(crate) fn index(self) -> usize {
        match self {
            Kind::Off => 0,
            Kind::Matrix => 1,
        }
    }
}

pub(crate) const RAIN_DEFAULT: u32 = 0x00ff00;

pub(crate) const RAIN_RAINBOW: u32 = 0x0100_0000;

pub(crate) const RAIN_HUES: usize = 9;
const RAINBOW_LEN: usize = RAIN_HUES * 4;

pub(crate) const RAIN_COLORS: [[u32; RAIN_HUES]; 4] = [
    [0xffffff, 0xff9a9a, 0xffc48a, 0xfff08a, 0xa6ffb0, 0x9af6ff, 0x9abaff, 0xd2a6ff, 0xffa6e0],
    [0xc0c0c0, 0xff3b3b, 0xff8c1a, 0xffe01a, 0x39ff14, 0x1af0ff, 0x3b7bff, 0xa64dff, 0xff4dc4],
    [0x8a8a8a, 0xd62020, 0xd96d00, 0xd4b400, 0x1fbf3a, 0x00b8c4, 0x1f5ad6, 0x7a2fd6, 0xd62f9a],
    [0x555555, 0x8f1414, 0x914800, 0x8c7700, 0x137a25, 0x00757d, 0x143a8f, 0x4f1d8f, 0x8f1f66],
];

pub(crate) const LEVELS: u8 = 10;
const STRENGTH: [f32; 10] = [0.05, 0.09, 0.14, 0.20, 0.27, 0.35, 0.45, 0.57, 0.75, 1.0];
const SPEED: [f32; 10] = [0.10, 0.15, 0.225, 0.30, 0.40, 0.55, 0.70, 0.90, 1.15, 1.55];

fn strength(level: u8) -> f32 {
    STRENGTH[(level.clamp(1, LEVELS) - 1) as usize]
}

pub(crate) fn speed(level: u8) -> f32 {
    SPEED[(level.clamp(1, LEVELS) - 1) as usize]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cell {
    pub(crate) ch: char,
    pub(crate) fg: u32,
    pub(crate) bg: u32,
}

pub(crate) fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 0xff) as f32, ((b >> s) & 0xff) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Rng {
        Rng(seed | 1)
    }
    pub(crate) fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub(crate) fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn seed_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0x5eed, |d| d.as_nanos() as u64)
}

pub(crate) struct Backdrop {
    pub(crate) kind: Kind,
    pub(crate) levels: [Levels; KINDS_COUNT],
    pub(crate) matrix_color: u32,
    pub(crate) rain_before: u32,
    pub(crate) stamp: u64,
    matrix: Matrix,
    size: (usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Levels {
    pub(crate) intensity: u8,
    pub(crate) speed: u8,
}

pub(crate) const DEFAULT_LEVELS: [Levels; KINDS_COUNT] = [Levels { intensity: 4, speed: 5 }, Levels { intensity: 10, speed: 3 }];

impl Backdrop {
    pub(crate) fn intensity(&self) -> u8 {
        self.levels[self.kind.index()].intensity
    }
    pub(crate) fn speed(&self) -> u8 {
        self.levels[self.kind.index()].speed
    }
    pub(crate) fn set_intensity(&mut self, v: u8) {
        self.levels[self.kind.index()].intensity = v.clamp(1, LEVELS);
    }
    pub(crate) fn set_speed(&mut self, v: u8) {
        self.levels[self.kind.index()].speed = v.clamp(1, LEVELS);
    }

    pub(crate) fn new() -> Backdrop {
        let seed = seed_now();
        Backdrop {
            kind: Kind::Matrix,
            levels: DEFAULT_LEVELS,
            matrix_color: RAIN_DEFAULT,
            rain_before: RAIN_DEFAULT,
            stamp: 0,
            matrix: Matrix::new(seed),
            size: (0, 0),
        }
    }

    pub(crate) fn animating(&self) -> bool {
        self.kind != Kind::Off
    }

    pub(crate) fn resize(&mut self, cols: usize, rows: usize) {
        if self.size != (cols, rows) {
            self.size = (cols, rows);
            self.stamp += 1;
            self.matrix.resize(cols, rows);
        }
    }

    pub(crate) fn advance(&mut self, dt: f32) -> bool {
        let dt = dt.min(0.25);
        let speed = speed(self.speed());
        let changed = match self.kind {
            Kind::Off => false,
            Kind::Matrix => self.matrix.advance(dt, speed),
        };
        if changed {
            self.stamp += 1;
        }
        changed
    }

    pub(crate) fn layer(&mut self, base: u32, out: &mut Vec<Cell>) {
        let (cols, rows) = self.size;
        out.clear();
        out.resize(cols * rows, Cell { ch: ' ', fg: base, bg: base });
        let s = strength(self.intensity());
        match self.kind {
            Kind::Off => {}
            Kind::Matrix => self.matrix.paint(base, self.matrix_color, s, out),
        }
    }
}

fn matrix_chars() -> Vec<char> {
    const SLOTS: usize = 3000;
    let kana: Vec<char> = std::iter::once(0xFF66u32).chain(0xFF70..=0xFF9D).filter_map(char::from_u32).filter(|&c| c != 'ﾛ').collect();
    let digits: Vec<char> = "0123456789ƧƐ".chars().collect();
    let symbols: Vec<char> = "+-*:=\".<>|¦^_".chars().collect();
    let mut v = Vec::with_capacity(SLOTS);
    for (set, share) in [(&kana, 2850), (&digits, 100), (&symbols, 50)] {
        let n = SLOTS * share / 3000;
        v.extend((0..n).map(|i| set[i % set.len()]));
    }
    v
}

const MATRIX_FADE: f32 = 0.922;
const MATRIX_STEPS_PER_SEC: f32 = 24.0;
const MATRIX_RESET: f32 = 0.975;
const MATRIX_TOP_ONLY_SECS: f32 = 7.5;
const HEAD_LIFT: f32 = 0.5;

struct Matrix {
    cols: usize,
    rows: usize,
    drops: Vec<i32>,
    cells: Vec<(char, f32, u8)>,
    hues: Vec<u8>,
    chars: Vec<char>,
    acc: f32,
    rained: f32,
    rng: Rng,
}

impl Matrix {
    fn new(seed: u64) -> Matrix {
        Matrix { cols: 0, rows: 0, drops: Vec::new(), cells: Vec::new(), hues: Vec::new(), chars: matrix_chars(), acc: 0.0, rained: 0.0, rng: Rng::new(seed ^ 0x6d61_7472) }
    }

    fn resize(&mut self, cols: usize, rows: usize) {
        let old = std::mem::take(&mut self.drops);
        let mut cells = vec![(' ', 0.0, 0); cols * rows];
        for y in 0..rows.min(self.rows) {
            for x in 0..cols.min(self.cols) {
                cells[y * cols + x] = self.cells[y * self.cols + x];
            }
        }
        let falling = |&d: &i32| d < self.rows as i32;
        self.drops = (0..cols).map(|i| old.get(i).copied().filter(falling).unwrap_or(rows as i32)).collect();
        self.cols = cols;
        self.rows = rows;
        self.cells = cells;
        let hues = std::mem::take(&mut self.hues);
        self.hues = (0..cols).map(|i| hues.get(i).copied().unwrap_or((i % RAINBOW_LEN) as u8)).collect();
    }

    fn step(&mut self) {
        for c in &mut self.cells {
            c.1 *= MATRIX_FADE;
            if c.1 < 0.02 {
                c.1 = 0.0;
            }
        }
        for i in 0..self.cols {
            let d = self.drops[i];
            if d >= 0 && (d as usize) < self.rows {
                let ch = self.chars[self.rng.below(self.chars.len())];
                self.cells[d as usize * self.cols + i] = (ch, 1.0, self.hues[i]);
            }
            if d >= 0 && d as usize >= self.rows && self.rng.f() > MATRIX_RESET {
                self.drops[i] = self.entry_row();
                self.next_hue(i);
            } else {
                self.drops[i] += 1;
            }
        }
    }

    fn entry_row(&mut self) -> i32 {
        if self.rained < MATRIX_TOP_ONLY_SECS {
            return 0;
        }
        let above = self.rows / 2;
        self.rng.below((self.rows + above).max(1)) as i32 - above as i32
    }

    fn next_hue(&mut self, i: usize) {
        let left = i.checked_sub(1).map(|j| self.hues[j]);
        let right = self.hues.get(i + 1).copied();
        let mut h = self.hues[i];
        loop {
            h = ((h as usize + 1) % RAINBOW_LEN) as u8;
            if Some(h) != left && Some(h) != right {
                break;
            }
        }
        self.hues[i] = h;
    }

    fn advance(&mut self, dt: f32, speed: f32) -> bool {
        self.rained += dt;
        self.acc += dt * speed * MATRIX_STEPS_PER_SEC;
        let mut n = 0;
        while self.acc >= 1.0 && n < 8 {
            self.step();
            self.acc -= 1.0;
            n += 1;
        }
        self.acc = self.acc.min(1.0);
        n > 0
    }

    fn paint(&self, base: u32, color: u32, s: f32, out: &mut [Cell]) {
        let k = (3.0 / s.max(0.01).sqrt()).round().clamp(3.0, 8.0);
        let ln_fade = MATRIX_FADE.ln();
        let palette: Vec<u32> = RAIN_COLORS.iter().flatten().copied().collect();
        for (cell, &(ch, b, hue)) in out.iter_mut().zip(&self.cells) {
            if b <= 0.0 {
                continue;
            }
            let color = if color == RAIN_RAINBOW { palette[hue as usize % palette.len()] } else { color };
            let color = if b >= 1.0 { mix(color, 0xffffff, HEAD_LIFT) } else { color };
            let age = (b.ln() / ln_fade).max(0.0);
            let q = MATRIX_FADE.powf((age / k).floor() * k);
            let a = q * s;
            if a < 0.03 {
                continue;
            }
            cell.ch = ch;
            cell.fg = mix(base, color, a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_drops_fall_and_fade() {
        let mut m = Matrix::new(7);
        m.resize(10, 5);
        m.drops = vec![0; 10];
        m.step();
        assert!(m.cells[..10].iter().all(|c| c.1 == 1.0));
        m.step();
        assert!(m.cells[..10].iter().all(|c| (c.1 - MATRIX_FADE).abs() < 1e-6));
        assert!(m.cells[10..20].iter().all(|c| c.1 == 1.0));
    }

    #[test]
    fn slow_rain_only_reports_frames_that_moved() {
        let mut b = Backdrop::new();
        b.kind = Kind::Matrix;
        b.set_speed(3);
        b.resize(40, 10);
        let stamp = b.stamp;
        let moved = (0..24).filter(|_| b.advance(1.0 / 24.0)).count();
        assert!(moved > 0 && moved < 24, "{moved} of 24 frames moved");
        assert_eq!(b.stamp - stamp, moved as u64, "the layer is rebuilt only for frames that moved");
    }

    #[test]
    fn thirty_six_distinct_rain_colours_none_is_the_default() {
        let all: Vec<u32> = RAIN_COLORS.iter().flatten().copied().collect();
        let distinct: std::collections::HashSet<u32> = all.iter().copied().collect();
        assert_eq!((all.len(), distinct.len()), (36, 36));
        assert!(!distinct.contains(&RAIN_DEFAULT));
    }

    #[test]
    fn rainbow_streams_keep_their_colour_and_the_next_one_changes() {
        let mut m = Matrix::new(7);
        m.resize(40, 5);
        m.drops = vec![0; 40];
        m.step();
        let mut out = vec![Cell { ch: ' ', fg: 0, bg: 0 }; 40 * 5];
        m.paint(0, RAIN_RAINBOW, 1.0, &mut out);
        let palette: Vec<u32> = RAIN_COLORS.iter().flatten().copied().collect();
        for x in 0..40 {
            assert_eq!(out[x].fg, mix(palette[x % 36], 0xffffff, HEAD_LIFT), "column {x} (a leading glyph)");
        }
        assert!(out[..40].windows(2).all(|w| w[0].fg != w[1].fg), "neighbours differ");
        for _ in 0..4 {
            m.step();
        }
        for x in 0..40 {
            assert!((0..5).all(|y| m.cells[y * 40 + x].2 == m.cells[x].2), "column {x} changed colour mid-stream");
        }
        let before = m.hues.clone();
        for _ in 0..2000 {
            m.step();
            for i in 0..40 {
                if i > 0 {
                    assert_ne!(m.hues[i], m.hues[i - 1], "neighbours share a colour");
                }
            }
        }
        assert!(m.hues.iter().zip(&before).any(|(a, b)| a != b), "new streams change colour");
    }

    #[test]
    fn rain_is_katakana_digits_and_symbols_one_cell_each() {
        let chars = matrix_chars();
        assert!(!chars.iter().any(char::is_ascii_alphabetic), "no Latin letters");
        assert!(!chars.iter().any(|c| ('\u{FF67}'..='\u{FF6F}').contains(c)), "no small katakana");
        assert!(!chars.contains(&'ﾛ'), "no box-like ﾛ");
        assert!(chars.iter().all(|&c| unicode_width::UnicodeWidthChar::width(c) == Some(1)));
        let distinct: std::collections::HashSet<char> = chars.iter().copied().collect();
        assert_eq!(distinct.len(), 46 + 12 + 13);
        let share = |f: fn(char) -> bool| chars.iter().filter(|&&c| f(c)).count() * 100 / chars.len();
        assert_eq!(share(|c| ('\u{FF66}'..='\u{FF9D}').contains(&c)), 95, "mostly katakana");
        assert_eq!(share(|c| c.is_ascii_digit() || c == 'Ƨ' || c == 'Ɛ'), 3);
    }

    #[test]
    fn each_streams_leading_glyph_is_brighter() {
        let mut m = Matrix::new(7);
        m.resize(4, 6);
        m.drops = vec![0; 4];
        for _ in 0..3 {
            m.step();
        }
        let mut out = vec![Cell { ch: ' ', fg: 0, bg: 0 }; 4 * 6];
        m.paint(0, RAIN_DEFAULT, 1.0, &mut out);
        assert_eq!(out[2 * 4].fg, mix(RAIN_DEFAULT, 0xffffff, HEAD_LIFT));
        assert_eq!(out[0].fg & 0xff00ff, 0, "the trail stays pure green");
    }

    #[test]
    fn rain_enters_from_the_top_for_seven_and_a_half_seconds_then_anywhere() {
        let mut m = Matrix::new(7);
        m.resize(100, 20);
        let starts = |m: &mut Matrix, frames: usize| {
            let mut rows = std::collections::HashSet::new();
            for _ in 0..frames {
                let before = m.drops.clone();
                m.advance(1.0 / 24.0, 1.0);
                rows.extend(m.drops.iter().zip(&before).filter(|(now, was)| now < was).map(|(now, _)| *now));
            }
            rows
        };
        let early = starts(&mut m, 60);
        assert_eq!(early, [0].into(), "the first streams enter at the top");
        m.resize(120, 40);
        assert_eq!(starts(&mut m, 118), [0].into(), "a resize doesn't start streams further down");
        assert!(starts(&mut m, 240).iter().any(|&row| row > 0), "then they start anywhere");
    }

    #[test]
    fn streams_start_at_random_heights() {
        let mut m = Matrix::new(7);
        m.rained = MATRIX_TOP_ONLY_SECS;
        m.resize(40, 30);
        let mut starts = std::collections::HashSet::new();
        for _ in 0..2000 {
            let before = m.drops.clone();
            m.step();
            starts.extend(m.drops.iter().zip(&before).filter(|(now, was)| now < was).map(|(now, _)| (*now).max(0)));
        }
        assert_eq!(starts.len(), 30, "every row starts a stream");
    }

    #[test]
    fn a_window_without_room_for_rain_does_not_panic() {
        let mut m = Matrix::new(7);
        m.resize(4, 0);
        for _ in 0..500 {
            m.step();
        }
    }

    #[test]
    fn new_streams_fall_through_the_top_row() {
        let mut m = Matrix::new(7);
        m.resize(20, 5);
        for _ in 0..2000 {
            m.step();
        }
        let mut lit = 0;
        for _ in 0..400 {
            m.step();
            lit += m.cells[..20].iter().filter(|c| c.1 == 1.0).count();
        }
        assert!(lit > 0, "no rain on the first line");
    }

    #[test]
    fn f5_toggles_off_and_digital_rain() {
        assert_eq!(Kind::Off.next(), Kind::Matrix);
        assert_eq!(Kind::Matrix.next(), Kind::Off);
        assert_eq!(Kind::parse("starlight3"), None, "other backgrounds are gone");
    }
}

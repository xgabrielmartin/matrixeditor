use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub(crate) const TAB: usize = 4;

pub(crate) fn byte_at(s: &str, col: usize) -> usize {
    s.char_indices().nth(col).map_or(s.len(), |(b, _)| b)
}

pub(crate) fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn char_width(c: char) -> usize {
    if c == '\t' {
        return 1;
    }
    if (c as u32) < 0x20 || c == '\u{7f}' {
        return 1;
    }
    c.width().unwrap_or(1)
}

pub(crate) fn cluster_width(g: &str) -> usize {
    let mut chars = g.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => char_width(c),
        (Some(c), _) if (c as u32) < 0x20 || c == '\u{7f}' => 1,
        _ => g.width().max(1),
    }
}

pub(crate) fn clusters(s: &str) -> impl Iterator<Item = (usize, usize, &str)> {
    let mut col = 0;
    s.grapheme_indices(true).map(move |(b, g)| {
        let at = col;
        col += g.chars().count();
        (at, b, g)
    })
}

pub(crate) fn snap_left(s: &str, col: usize) -> usize {
    clusters(s).map(|(c, _, _)| c).take_while(|&c| c <= col).last().unwrap_or(0)
}

pub(crate) fn snap_right(s: &str, col: usize) -> usize {
    clusters(s).map(|(c, _, _)| c).find(|&c| c >= col).unwrap_or_else(|| char_len(s))
}

pub(crate) fn display_col(s: &str, col: usize) -> usize {
    let mut x = 0;
    for (c, _, g) in clusters(s) {
        if c >= col {
            break;
        }
        x += if g == "\t" { TAB - x % TAB } else { cluster_width(g) };
    }
    x
}

pub(crate) fn col_at_display(s: &str, x: usize) -> usize {
    let mut at = 0;
    for (i, _, g) in clusters(s) {
        let w = if g == "\t" { TAB - at % TAB } else { cluster_width(g) };
        if x < at + w {
            return if x - at > (w - 1) / 2 && w > 1 { i + g.chars().count() } else { i };
        }
        at += w;
    }
    char_len(s)
}
pub(crate) fn wrap_rows(line: &str, width: usize) -> Vec<(usize, usize, usize)> {
    let width = width.max(1);
    let mut rows = vec![(0, 0, 0)];
    let (mut row_d, mut d) = (0, 0);
    let mut brk = None;
    for (i, b, g) in clusters(line) {
        let w = if g == "\t" { TAB - d % TAB } else { cluster_width(g) };
        if d + w - row_d > width && d > row_d {
            let at = brk.take().unwrap_or((i, d, b));
            rows.push(at);
            row_d = at.1;
            if d + w - row_d > width && d > row_d {
                rows.push((i, d, b));
                row_d = d;
            }
        }
        d += w;
        if g == " " || g == "\t" {
            brk = Some((i + 1, d, b + 1));
        }
    }
    rows
}

pub(crate) fn row_of(rows: &[(usize, usize, usize)], col: usize) -> usize {
    rows.iter().rposition(|r| r.0 <= col).unwrap_or(0)
}

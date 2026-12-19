use std::path::PathBuf;

use crate::domain::background::{Kind, LEVELS, RAIN_DEFAULT, RAIN_RAINBOW};
use crate::domain::settings::{CaretShape, FileView, Settings};
use crate::domain::theme::parse_hex;
use crate::store::paths;

fn path() -> Option<PathBuf> {
    paths::config_dir().map(|d| d.join("settings"))
}

pub(crate) fn language() -> Option<String> {
    let text = path().and_then(|p| std::fs::read_to_string(p).ok())?;
    text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "language").map(|(_, v)| v.trim().to_string())
}

pub(crate) fn read() -> Option<String> {
    path().and_then(|p| std::fs::read_to_string(p).ok())
}

pub(crate) fn write(text: &str) -> bool {
    path().is_some_and(|p| paths::write_config_file(&p, text).is_ok())
}

pub(crate) fn parse(text: &str, mut s: Settings) -> Settings {
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        let level = || v.parse::<u8>().ok().map(|n| n.clamp(1, LEVELS));
        match k {
            "background" => s.background = Kind::parse(v).unwrap_or(s.background),
            "line_numbers" => s.line_numbers = v != "false",
            "soft_wrap" => s.soft_wrap = v == "true",
            "theme" => s.theme = v.to_string(),
            "rain_color" => s.rain_color = if v == "rainbow" { RAIN_RAINBOW } else { parse_hex(v).unwrap_or(RAIN_DEFAULT) },
            "transparent" => s.transparent = v != "false",
            "cursor" => s.cursor = CaretShape::parse(v).unwrap_or(s.cursor),
            "cursor_blink" => s.cursor_blink = level().unwrap_or(s.cursor_blink),
            "file_view" => s.file_view = FileView::parse(v).unwrap_or(s.file_view),
            "show_hidden_files" => s.show_hidden_files = v == "true",
            "language" => s.language = v.to_string(),
            _ => {
                for kind in Kind::all().skip(1) {
                    let slot = &mut s.levels[kind.index()];
                    if k == format!("{}_intensity", kind.key()) {
                        slot.intensity = level().unwrap_or(slot.intensity);
                    } else if k == format!("{}_speed", kind.key()) {
                        slot.speed = level().unwrap_or(slot.speed);
                    }
                }
            }
        }
    }
    s
}

pub(crate) fn render(s: &Settings) -> String {
    format!(
        "background={}\n{}rain_color={}\nline_numbers={}\nsoft_wrap={}\ntheme={}\ntransparent={}\nfile_view={}\nshow_hidden_files={}\ncursor={}\ncursor_blink={}\nlanguage={}\n",
        s.background.key(),
        Kind::all()
            .skip(1)
            .map(|k| format!("{0}_intensity={1}\n{0}_speed={2}\n", k.key(), s.levels[k.index()].intensity, s.levels[k.index()].speed))
            .collect::<String>(),
        match s.rain_color {
            RAIN_DEFAULT => "default".to_string(),
            RAIN_RAINBOW => "rainbow".to_string(),
            c => format!("#{c:06x}"),
        },
        s.line_numbers,
        s.soft_wrap,
        s.theme,
        s.transparent,
        s.file_view.name(),
        s.show_hidden_files,
        s.cursor.name(),
        s.cursor_blink,
        s.language
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::background::DEFAULT_LEVELS;

    fn defaults() -> Settings {
        Settings {
            background: Kind::Matrix,
            levels: DEFAULT_LEVELS,
            rain_color: RAIN_DEFAULT,
            line_numbers: true,
            soft_wrap: false,
            theme: String::new(),
            transparent: false,
            file_view: FileView::List,
            show_hidden_files: false,
            cursor: CaretShape::Line,
            cursor_blink: 5,
            language: String::new(),
        }
    }

    #[test]
    fn the_file_format_is_unchanged() {
        let text = "background=matrix\nmatrix_intensity=12\nmatrix_speed=0\nrain_color=#ABC\nline_numbers=no\nsoft_wrap=yes\ntheme=Nope\ntransparent=1\nfile_view=icon\nshow_hidden_files=true\ncursor=block\ncursor_blink=7\nlanguage=ja\n";
        let s = parse(text, defaults());
        assert_eq!(
            render(&s),
            "background=matrix\nmatrix_intensity=10\nmatrix_speed=1\nrain_color=#aabbcc\nline_numbers=true\nsoft_wrap=false\ntheme=Nope\ntransparent=true\nfile_view=icon\nshow_hidden_files=true\ncursor=block\ncursor_blink=7\nlanguage=ja\n"
        );
        assert_eq!(parse(&render(&s), defaults()), s);
        assert_eq!(parse("rain_color=rainbow\n", defaults()).rain_color, RAIN_RAINBOW);
        assert!(render(&parse("rain_color=oops\n", defaults())).contains("rain_color=default\n"));
    }
}

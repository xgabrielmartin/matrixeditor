use std::path::{Path, PathBuf};

const FONT: &str = if cfg!(target_os = "macos") {
    "Hiragino Sans"
} else if cfg!(windows) {
    "Yu Gothic"
} else {
    "Noto Sans CJK JP"
};

fn config_text() -> String {
    format!(
        "local wezterm = require 'wezterm'\n\
         return {{\n  font = wezterm.font_with_fallback({{ 'JetBrains Mono', '{FONT}' }}),\n}}\n"
    )
}

pub fn check() -> Option<String> {
    let in_wezterm = std::env::var_os("TERM_PROGRAM").is_some_and(|t| t == "WezTerm");
    if cfg!(test) || !in_wezterm {
        return None;
    }
    let home = dirs::home_dir()?;
    let mut configs: Vec<PathBuf> = Vec::new();
    configs.extend(std::env::var_os("WEZTERM_CONFIG_FILE").map(PathBuf::from));
    configs.extend(std::env::var_os("XDG_CONFIG_HOME").map(|x| PathBuf::from(x).join("wezterm/wezterm.lua")));
    configs.push(home.join(".config/wezterm/wezterm.lua"));
    let marker = crate::store::settings_file::config_dir()?.join("wezterm-checked");
    check_in(&home, &configs, &marker)
}

fn check_in(home: &Path, configs: &[PathBuf], marker: &Path) -> Option<String> {
    if marker.exists() {
        return None;
    }
    let own = home.join(".wezterm.lua");
    let message = if own.exists() || configs.iter().any(|c| c.exists()) {
        crate::i18n::trf("msg.wez_font", &[("font", &FONT)])
    } else {
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&own)
            .and_then(|mut f| std::io::Write::write_all(&mut f, config_text().as_bytes()));
        if made.is_err() {
            return None;
        }
        crate::i18n::tr("msg.wez_wrote").into()
    };
    if let Some(dir) = marker.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(marker, "");
    Some(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("matrixeditor-wezterm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn writes_a_config_once_when_there_is_none() {
        let home = temp("none");
        let marker = home.join("cfg/wezterm-checked");
        assert!(check_in(&home, &[], &marker).unwrap().starts_with("Wrote"));
        let text = std::fs::read_to_string(home.join(".wezterm.lua")).unwrap();
        assert!(text.contains(FONT));
        assert_eq!(check_in(&home, &[], &marker), None, "only the first time");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn leaves_an_existing_config_alone() {
        let home = temp("existing");
        let theirs = home.join("wezterm.lua");
        std::fs::write(&theirs, "return {}\n").unwrap();
        let marker = home.join("cfg/wezterm-checked");
        assert!(check_in(&home, std::slice::from_ref(&theirs), &marker).unwrap().starts_with("Rain needs font"));
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "return {}\n");
        assert!(!home.join(".wezterm.lua").exists());
        let _ = std::fs::remove_dir_all(&home);
    }
}

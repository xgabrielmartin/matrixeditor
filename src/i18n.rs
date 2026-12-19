use std::collections::HashMap;
use std::sync::OnceLock;

const FILES: &[(&str, &str)] = &[
    ("en", include_str!("lang/en.txt")),
    ("en-GB", include_str!("lang/en-GB.txt")),
    ("ar", include_str!("lang/ar.txt")),
    ("bg", include_str!("lang/bg.txt")),
    ("bn", include_str!("lang/bn.txt")),
    ("ca", include_str!("lang/ca.txt")),
    ("cs", include_str!("lang/cs.txt")),
    ("da", include_str!("lang/da.txt")),
    ("de", include_str!("lang/de.txt")),
    ("el", include_str!("lang/el.txt")),
    ("es", include_str!("lang/es.txt")),
    ("es-419", include_str!("lang/es-419.txt")),
    ("et", include_str!("lang/et.txt")),
    ("eu", include_str!("lang/eu.txt")),
    ("fa", include_str!("lang/fa.txt")),
    ("fi", include_str!("lang/fi.txt")),
    ("fr", include_str!("lang/fr.txt")),
    ("fr-CA", include_str!("lang/fr-CA.txt")),
    ("gl", include_str!("lang/gl.txt")),
    ("he", include_str!("lang/he.txt")),
    ("hi", include_str!("lang/hi.txt")),
    ("hr", include_str!("lang/hr.txt")),
    ("hu", include_str!("lang/hu.txt")),
    ("id", include_str!("lang/id.txt")),
    ("it", include_str!("lang/it.txt")),
    ("ja", include_str!("lang/ja.txt")),
    ("ko", include_str!("lang/ko.txt")),
    ("lt", include_str!("lang/lt.txt")),
    ("lv", include_str!("lang/lv.txt")),
    ("ms", include_str!("lang/ms.txt")),
    ("nb", include_str!("lang/nb.txt")),
    ("nl", include_str!("lang/nl.txt")),
    ("pl", include_str!("lang/pl.txt")),
    ("pt-BR", include_str!("lang/pt-BR.txt")),
    ("pt-PT", include_str!("lang/pt-PT.txt")),
    ("ro", include_str!("lang/ro.txt")),
    ("ru", include_str!("lang/ru.txt")),
    ("sk", include_str!("lang/sk.txt")),
    ("sl", include_str!("lang/sl.txt")),
    ("sr", include_str!("lang/sr.txt")),
    ("sr-Latn", include_str!("lang/sr-Latn.txt")),
    ("sv", include_str!("lang/sv.txt")),
    ("th", include_str!("lang/th.txt")),
    ("tr", include_str!("lang/tr.txt")),
    ("uk", include_str!("lang/uk.txt")),
    ("vi", include_str!("lang/vi.txt")),
    ("zh-Hans", include_str!("lang/zh-Hans.txt")),
    ("zh-Hant", include_str!("lang/zh-Hant.txt")),
    ("zh-HK", include_str!("lang/zh-HK.txt")),
];

struct Table {
    words: HashMap<&'static str, &'static str>,
}

static TABLE: OnceLock<Table> = OnceLock::new();

fn parse(file: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    file.lines().filter_map(|l| {
        let l = l.trim_start();
        if l.is_empty() || l.starts_with('#') {
            return None;
        }
        let (k, v) = l.split_once(" = ")?;
        Some((k.trim(), v))
    })
}

fn file(tag: &str) -> Option<&'static str> {
    FILES.iter().find(|(t, _)| *t == tag).map(|(_, f)| *f)
}

fn build(tag: &str) -> Table {
    let mut words: HashMap<&str, &str> = parse(file("en").unwrap_or("")).collect();
    let base = match tag {
        "zh-HK" => Some("zh-Hant"),
        "pt-PT" => Some("pt-BR"),
        _ => tag.split_once('-').map(|(b, _)| b),
    };
    if let Some(f) = base.and_then(file) {
        words.extend(parse(f));
    }
    if let Some(f) = file(tag) {
        words.extend(parse(f));
    }
    Table { words }
}

pub(crate) fn init(setting: Option<&str>) {
    let tag = setting.filter(|s| !s.eq_ignore_ascii_case("auto")).and_then(supported).or_else(detect).unwrap_or("en");
    let _ = TABLE.set(build(tag));
}

fn table() -> &'static Table {
    TABLE.get_or_init(|| build("en"))
}

pub(crate) fn tr(key: &'static str) -> &'static str {
    table().words.get(key).copied().unwrap_or(key)
}

pub(crate) fn trf(key: &'static str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut s = tr(key).to_string();
    for (name, value) in args {
        s = s.replace(&format!("{{{name}}}"), &value.to_string());
    }
    s
}

fn supported(name: &str) -> Option<&'static str> {
    let name = name.trim();
    let latin = name.contains("@latin") || name.contains("-Latn") || name.contains("_Latn");
    let name = name.split(['.', '@']).next().unwrap_or("");
    let mut parts = name.split(['_', '-']).filter(|p| !p.is_empty());
    let lang = parts.next()?.to_ascii_lowercase();
    let rest: Vec<String> = parts.map(str::to_string).collect();
    let has = |s: &str| rest.iter().any(|p| p.eq_ignore_ascii_case(s));
    let tag: &str = match lang.as_str() {
        "c" | "posix" => return None,
        "zh" => {
            if has("Hant") {
                if has("HK") || has("MO") { "zh-HK" } else { "zh-Hant" }
            } else if has("Hans") || has("CN") || has("SG") {
                "zh-Hans"
            } else if has("HK") || has("MO") {
                "zh-HK"
            } else if has("TW") {
                "zh-Hant"
            } else {
                "zh-Hans"
            }
        }
        "sr" => if latin { "sr-Latn" } else { "sr" },
        "no" | "nn" | "nb" => "nb",
        "iw" => "he",
        "in" => "id",
        "pt" => if has("PT") || has("AO") || has("MZ") { "pt-PT" } else { "pt-BR" },
        "en" => if ["GB", "AU", "NZ", "IE", "IN", "ZA"].iter().any(|r| has(r)) { "en-GB" } else { "en" },
        "fr" => if has("CA") { "fr-CA" } else { "fr" },
        "es" => {
            const SPAIN: [&str; 3] = ["ES", "GQ", "EA"];
            match rest.iter().find(|p| p.len() == 2 || p.len() == 3) {
                Some(r) if !SPAIN.iter().any(|s| r.eq_ignore_ascii_case(s)) => "es-419",
                _ => "es",
            }
        }
        other => other,
    };
    FILES.iter().map(|(t, _)| *t).find(|t| *t == tag)
}

fn detect() -> Option<&'static str> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let mut names: Vec<String> = Vec::new();
    names.extend(var("LC_ALL"));
    names.extend(var("LC_MESSAGES"));
    if let Some(l) = var("LANGUAGE") {
        names.extend(l.split(':').next().map(str::to_string));
    }
    names.extend(os::preferred());
    names.extend(var("LANG"));
    names.iter().find_map(|n| supported(n))
}

#[cfg(target_os = "macos")]
mod os {
    use std::ffi::{c_char, c_void, CStr};

    type CFTypeRef = *const c_void;
    const UTF8: u32 = 0x0800_0100;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFLocaleCopyPreferredLanguages() -> CFTypeRef;
        fn CFArrayGetCount(a: CFTypeRef) -> isize;
        fn CFArrayGetValueAtIndex(a: CFTypeRef, i: isize) -> CFTypeRef;
        fn CFStringGetCString(s: CFTypeRef, buf: *mut c_char, len: isize, encoding: u32) -> u8;
        fn CFRelease(t: CFTypeRef);
    }

    pub(crate) fn preferred() -> Vec<String> {
        let mut out = Vec::new();
        unsafe {
            let list = CFLocaleCopyPreferredLanguages();
            if list.is_null() {
                return out;
            }
            for i in 0..CFArrayGetCount(list) {
                let s = CFArrayGetValueAtIndex(list, i);
                let mut buf = [0 as c_char; 128];
                if !s.is_null() && CFStringGetCString(s, buf.as_mut_ptr(), buf.len() as isize, UTF8) != 0 {
                    out.push(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned());
                }
            }
            CFRelease(list);
        }
        out
    }
}

#[cfg(windows)]
mod os {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserPreferredUILanguages(flags: u32, count: *mut u32, buf: *mut u16, len: *mut u32) -> i32;
        fn GetUserDefaultLocaleName(buf: *mut u16, len: i32) -> i32;
    }
    const MUI_LANGUAGE_NAME: u32 = 0x8;

    pub(crate) fn preferred() -> Vec<String> {
        let mut out = Vec::new();
        unsafe {
            let (mut count, mut len) = (0u32, 0u32);
            if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, std::ptr::null_mut(), &mut len) != 0 && len > 0 {
                let mut buf = vec![0u16; len as usize];
                if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, buf.as_mut_ptr(), &mut len) != 0 {
                    out.extend(buf.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy));
                }
            }
            let mut buf = [0u16; 85];
            let n = GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32);
            if n > 1 {
                out.push(String::from_utf16_lossy(&buf[..n as usize - 1]));
            }
        }
        out
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod os {
    pub(crate) fn preferred() -> Vec<String> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_names_map_to_tags() {
        assert_eq!(supported("pt_BR.UTF-8"), Some("pt-BR"));
        assert_eq!(supported("pt-PT"), Some("pt-PT"));
        assert_eq!(supported("pt"), Some("pt-BR"));
        assert_eq!(supported("zh-Hans-CN"), Some("zh-Hans"));
        assert_eq!(supported("zh_TW.UTF-8"), Some("zh-Hant"));
        assert_eq!(supported("zh-Hant-HK"), Some("zh-HK"));
        assert_eq!(supported("sr_RS@latin"), Some("sr-Latn"));
        assert_eq!(supported("sr-Latn-RS"), Some("sr-Latn"));
        assert_eq!(supported("sr_RS.UTF-8"), Some("sr"));
        assert_eq!(supported("es_MX.UTF-8"), Some("es-419"));
        assert_eq!(supported("es-419"), Some("es-419"));
        assert_eq!(supported("es_ES"), Some("es"));
        assert_eq!(supported("de_DE.UTF-8"), Some("de"));
        assert_eq!(supported("en_GB"), Some("en-GB"));
        assert_eq!(supported("nn_NO"), Some("nb"));
        assert_eq!(supported("C.UTF-8"), None);
        assert_eq!(supported("POSIX"), None);
        assert_eq!(supported("xx_YY"), None);
    }

    #[test]
    fn every_language_has_every_placeholder() {
        let en: HashMap<_, _> = parse(file("en").unwrap()).collect();
        for (tag, f) in FILES {
            for (k, v) in parse(f) {
                let Some(e) = en.get(k) else { panic!("{tag}: unknown key {k}") };
                let holes = |s: &str| {
                    let mut h: Vec<String> = s.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|(n, _)| n.to_string()).collect();
                    h.sort();
                    h
                };
                assert_eq!(holes(v), holes(e), "{tag}: {k}");
            }
        }
    }

    #[test]
    fn full_languages_have_every_key() {
        let en: Vec<_> = parse(file("en").unwrap()).map(|(k, _)| k).collect();
        for (tag, f) in FILES {
            if ["en-GB", "es-419", "fr-CA", "pt-PT", "zh-HK"].contains(tag) {
                continue;
            }
            let have: HashMap<_, _> = parse(f).collect();
            let missing: Vec<_> = en.iter().filter(|k| !have.contains_key(*k)).collect();
            assert!(missing.is_empty(), "{tag} is missing {missing:?}");
        }
    }

    #[test]
    fn regional_files_fall_back() {
        let t = build("zh-HK");
        assert_eq!(t.words.get("menu.file"), parse(file("zh-Hant").unwrap()).find(|(k, _)| *k == "menu.file").map(|(_, v)| v).as_ref());
        let t = build("en-GB");
        assert_eq!(t.words.get("menu.file"), Some(&"File"));
    }
}

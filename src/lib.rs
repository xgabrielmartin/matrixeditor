mod app;
mod domain;
mod i18n;
mod platform;
mod store;
mod term;
mod ui;

#[cfg(test)]
mod tests;

#[cfg(test)]
static TEST_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

use std::path::PathBuf;

pub fn start() -> anyhow::Result<()> {
    #[cfg(all(unix, not(target_os = "macos")))]
    if std::env::args().nth(1).as_deref() == Some(platform::clipboard::HOLD) {
        return platform::clipboard::hold();
    }
    i18n::init(store::settings_file::language().as_deref());
    let arg = std::env::args().nth(1);
    match arg.as_deref() {
        Some("-h" | "--help") => {
            println!("{}", i18n::tr("cli.usage").replace("\\n", "\n"));
            return Ok(());
        }
        Some("-V" | "--version") => {
            println!("Matrix Editor (me) {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => {}
    }
    let mut app = app::App::new(arg.map(PathBuf::from));
    let result = term::run(&mut app);
    platform::clipboard::hand_over();
    result
}

mod app;
mod bg;
mod browser;
mod clip;
mod doc;
mod i18n;
mod settings;
mod syntax;
mod theme;
mod theme_ui;
mod ui;
mod wezterm;

#[cfg(test)]
pub static TEST_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

use std::io::{self, stdout, BufWriter, Write};
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event,
    KeyEventKind, MouseEvent, MouseEventKind, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::{cursor, execute, queue};
use crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate, disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

fn restore_terminal(enhanced: bool) {
    let _ = disable_raw_mode();
    if enhanced {
        let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
    }
    let _ = execute!(
        stdout(),
        crossterm::style::Print("\x1b]112\x07"),
        DisableBracketedPaste,
        DisableMouseCapture,
        LeaveAlternateScreen,
        cursor::SetCursorStyle::DefaultUserShape,
        cursor::Show
    );
}

pub fn start() -> anyhow::Result<()> {
    i18n::init(settings::language().as_deref());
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

    enable_raw_mode()?;
    let mut enhanced = false;
    let result = session(&mut app, &mut enhanced);
    restore_terminal(enhanced);
    result
}

fn session(app: &mut app::App, enhanced_out: &mut bool) -> anyhow::Result<()> {
    execute!(stdout(), EnterAlternateScreen, EnableMouseCapture, crossterm::terminal::SetTitle("Matrix Editor"))?;
    let _ = execute!(stdout(), EnableBracketedPaste);
    let enhanced = crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false)
        && execute!(stdout(), PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)).is_ok();
    *enhanced_out = enhanced;
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal(enhanced);
        default_hook(info);
    }));

    let out = BufWriter::with_capacity(1 << 20, stdout());
    let mut terminal = Terminal::new(CrosstermBackend::new(out))?;
    run(&mut terminal, app)
}

fn draw(terminal: &mut Terminal<CrosstermBackend<BufWriter<io::Stdout>>>, app: &mut app::App) -> anyhow::Result<()> {
    let started = std::time::Instant::now();
    queue!(terminal.backend_mut(), BeginSynchronizedUpdate, cursor::Hide)?;
    if std::mem::take(&mut app.caret_shape_dirty) {
        let shape = if app.nav { app::CaretShape::Block } else { app.caret_shape };
        let style = match shape {
            app::CaretShape::Line => cursor::SetCursorStyle::SteadyBar,
            app::CaretShape::Block => cursor::SetCursorStyle::SteadyBlock,
            app::CaretShape::Underscore => cursor::SetCursorStyle::SteadyUnderScore,
        };
        queue!(terminal.backend_mut(), style)?;
    }
    let want = app.theme.cursor_color();
    if want != app.cursor_color_sent {
        match want {
            Some(c) => queue!(terminal.backend_mut(), crossterm::style::Print(format!("\x1b]12;#{c:06x}\x07")))?,
            None => queue!(terminal.backend_mut(), crossterm::style::Print("\x1b]112\x07"))?,
        }
        app.cursor_color_sent = want;
    }
    if std::mem::take(&mut app.repaint) {
        terminal.clear()?;
    }
    terminal.draw(|f| ui::draw(f, app))?;
    let out = terminal.backend_mut();
    if let Some((x, y)) = app.caret {
        queue!(out, cursor::MoveTo(x, y))?;
        if app.caret_on() && !app.caret_painted {
            queue!(out, cursor::Show)?;
        }
    }
    queue!(out, EndSynchronizedUpdate)?;
    let drawn = started.elapsed();
    out.flush()?;
    trace(format_args!("frame draw {:.2}ms total {:.2}ms", drawn.as_secs_f64() * 1e3, started.elapsed().as_secs_f64() * 1e3));
    Ok(())
}

fn trace(line: std::fmt::Arguments) {
    use std::sync::OnceLock;
    static FILE: OnceLock<Option<std::sync::Mutex<std::fs::File>>> = OnceLock::new();
    let file = FILE.get_or_init(|| {
        let path = std::env::var_os("MATRIXEDITOR_TRACE")?;
        std::fs::OpenOptions::new().create(true).append(true).open(path).ok().map(std::sync::Mutex::new)
    });
    if let Some(f) = file {
        if let Ok(mut f) = f.lock() {
            let _ = writeln!(f, "{:?} {line}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() % 100_000);
        }
    }
}

fn run(terminal: &mut Terminal<CrosstermBackend<BufWriter<io::Stdout>>>, app: &mut app::App) -> anyhow::Result<()> {
    let mut redraw = true;
    loop {
        if redraw {
            draw(terminal, app)?;
            redraw = false;
        }
        if app.quit {
            return Ok(());
        }
        if event::poll(app.wait())? {
            let started = std::time::Instant::now();
            loop {
                let ev = event::read()?;
                if app.menu.is_none() && matches!(ev, Event::Key(_) | Event::Paste(_) | Event::Mouse(MouseEvent { kind: MouseEventKind::Down(_) | MouseEventKind::Drag(_) | MouseEventKind::ScrollUp | MouseEventKind::ScrollDown, .. })) {
                    app.poke_caret();
                }
                let handled = match ev {
                    Event::Key(k) if k.kind != KeyEventKind::Release => {
                        app.on_key(k);
                        true
                    }
                    Event::Mouse(m) => app.on_mouse(m),
                    Event::Paste(s) => {
                        app.paste_text(&s);
                        true
                    }
                    Event::Resize(..) => true,
                    _ => false,
                };
                redraw |= handled;
                if app.quit || started.elapsed() >= Duration::from_millis(4) || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        redraw |= app.tick();
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn rapid_scrolling_keeps_every_line_drawn() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("edit-scroll-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let path = dir.join("long.txt");
        let lines = 500;
        let text: String = (1..=lines).map(|i| format!("line {i} the quick brown fox\n")).collect();
        std::fs::write(&path, text).unwrap();
        let mut app = crate::app::App::new(Some(path));
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        let wheel = |kind| MouseEvent { kind, column: 30, row: 10, modifiers: KeyModifiers::NONE };
        for round in 0..600 {
            let kind = if (round / 41) % 2 == 0 { MouseEventKind::ScrollDown } else { MouseEventKind::ScrollUp };
            app.on_mouse(wheel(kind));
            if round % 3 == 0 {
                term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
            }
            let buf = term.backend().buffer().clone();
            let text = app.layout.text;
            for r in 0..text.height {
                let n = app.scroll_y + r as usize;
                if n >= lines || round % 3 != 0 {
                    continue;
                }
                let row: String = (text.x..text.x + text.width).map(|x| buf[(x, text.y + r)].symbol().to_string()).collect();
                assert!(row.starts_with(&format!("line {} the quick", n + 1)), "round {round}, row {r}: {row:?}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod confirm_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use crate::app::{App, Mode};

    fn app_with_changes(dir: &std::path::Path) -> App {
        std::env::set_var("XDG_CONFIG_HOME", dir);
        let _ = std::fs::remove_file(dir.join("matrixeditor/places"));
        let path = dir.join("note.txt");
        std::fs::write(&path, "old\n").unwrap();
        let mut app = App::new(Some(path));
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        assert!(matches!(app.mode, Mode::Confirm(_)), "quitting with changes asks first");
        app
    }

    #[test]
    fn save_changes_dialog_answers_to_y_n_c() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("edit-confirm-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let mut app = app_with_changes(&dir);
        app.on_key(KeyEvent::new(KeyCode::Char('C'), KeyModifiers::SHIFT));
        assert!(app.mode == Mode::Edit && !app.quit);
        app.on_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.mode == Mode::Edit && !app.quit);

        let mut app = app_with_changes(&dir);
        app.on_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        assert!(app.quit);
        assert_eq!(std::fs::read_to_string(dir.join("note.txt")).unwrap(), "old\n");

        let mut app = app_with_changes(&dir);
        app.on_key(KeyEvent::new(KeyCode::Char('Y'), KeyModifiers::SHIFT));
        assert!(app.quit);
        assert_eq!(std::fs::read_to_string(dir.join("note.txt")).unwrap(), "xold\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod empty_quit_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn typed_then_erased_untitled_quits_without_asking() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-emptyquit-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = crate::app::App::new(None);
        app.on_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        assert!(app.doc.dirty);
        app.on_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        assert!(app.quit, "empty untitled buffer quits with no save prompt");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod nav_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn wasd_mode_moves_and_never_types() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-nav-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let path = dir.join("n.txt");
        std::fs::write(&path, "one two\nthree\n").unwrap();
        let mut app = crate::app::App::new(Some(path));
        let key = |c: KeyCode, m: KeyModifiers| KeyEvent::new(c, m);
        app.on_key(key(KeyCode::F(4), KeyModifiers::NONE));
        assert!(app.nav);
        for c in "ddx".chars() {
            app.on_key(key(KeyCode::Char(c), KeyModifiers::NONE));
        }
        assert_eq!(app.doc.lines, vec!["one two", "three"], "letters must not type in WASD mode");
        assert_eq!((app.doc.cursor.line, app.doc.cursor.col), (0, 2));
        app.on_key(key(KeyCode::Char('e'), KeyModifiers::NONE));
        assert_eq!(app.doc.cursor.col, 4, "E jumps to the next word");
        app.on_key(key(KeyCode::Char('S'), KeyModifiers::SHIFT));
        assert!(app.doc.selection().is_some(), "Shift+S selects downwards");
        app.on_key(key(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!app.nav);
        app.on_key(key(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(app.doc.dirty, "typing works again after Esc");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod redraw_tests {
    use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn pointer_moves_over_the_same_thing_draw_nothing() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-redraw-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = crate::app::App::new(None);
        let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        let moved = |column, row| MouseEvent { kind: MouseEventKind::Moved, column, row, modifiers: KeyModifiers::NONE };
        assert!(app.on_mouse(moved(30, 10)), "first move over the text changes the hover");
        assert!(!app.on_mouse(moved(31, 10)), "still over the text: no frame needed");
        assert!(app.on_mouse(moved(3, 0)), "over the File title: it lights up");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod save_as_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use crate::app::App;

    #[test]
    fn save_as_never_overwrites_an_existing_file() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-saveas-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let (original, copy) = (dir.join("example.c"), dir.join("copy.c"));
        std::fs::write(&original, "old\n").unwrap();
        let mut app = App::new(Some(original.clone()));
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        let save_as = |app: &mut App, to: &std::path::Path| {
            app.on_key(KeyEvent::new(KeyCode::F(12), KeyModifiers::NONE));
            app.input.set(&to.to_string_lossy());
            app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        };
        save_as(&mut app, &original);
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "old\n", "the existing file is left alone");
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        save_as(&mut app, &copy);
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "xold\n");
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "old\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod replace_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn replace_one_then_all_each_undo_in_one_step() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-replace-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = crate::app::App::new(None);
        app.doc.lines = vec!["cat dog cat".into(), "Cat".into()];
        let key = |app: &mut crate::app::App, c: KeyCode, m: KeyModifiers| app.on_key(KeyEvent::new(c, m));
        key(&mut app, KeyCode::Char('h'), KeyModifiers::CONTROL);
        for c in "cat".chars() {
            key(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
        }
        key(&mut app, KeyCode::Tab, KeyModifiers::NONE);
        for c in "owl".chars() {
            key(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
        }
        assert_eq!(app.doc.lines[0], "cat dog cat", "typing in the Replace field changes nothing yet");
        key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(app.doc.lines[0], "owl dog cat");
        key(&mut app, KeyCode::Enter, KeyModifiers::ALT);
        assert_eq!(app.doc.lines, vec!["owl dog owl", "owl"], "Replace All ignores case unless Aa is on");
        key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        key(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
        assert_eq!(app.doc.lines, vec!["owl dog cat", "Cat"]);
        key(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
        assert_eq!(app.doc.lines, vec!["cat dog cat", "Cat"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod wrap_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn soft_wrap_shows_long_lines_on_several_rows_and_down_follows_them() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-wrap-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = crate::app::App::new(None);
        app.doc.lines = vec!["alpha beta gamma delta epsilon zeta eta theta".into(), "end".into()];
        app.run(crate::app::Action::ToggleWrap);
        let mut term = Terminal::new(TestBackend::new(30, 12)).unwrap();
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        let t = app.layout.text;
        let row = |term: &Terminal<TestBackend>, r: u16| -> String {
            let buf = term.backend().buffer();
            (t.x..t.x + t.width).map(|x| buf[(x, t.y + r)].symbol().to_string()).collect::<String>().trim_end().to_string()
        };
        assert_eq!(row(&term, 0), "alpha beta gamma delta");
        assert_eq!(row(&term, 1), "epsilon zeta eta theta");
        assert_eq!(row(&term, 2), "end");
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.doc.cursor.line, 0, "Down goes to the next screen row of the same line");
        assert_eq!(app.doc.cursor.col, 23);
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.doc.cursor.line, 1);
        app.run(crate::app::Action::ToggleWrap);
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        assert!(row(&term, 0).starts_with("alpha beta gamma delta e"), "off again: one row per line");
        assert!(std::fs::read_to_string(dir.join("matrixeditor/settings")).unwrap().contains("soft_wrap=false"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod reopen_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn a_file_reopens_where_the_cursor_was_left() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-reopen-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let path = dir.join("r.txt");
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        let mut app = crate::app::App::new(Some(path.clone()));
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        assert!(app.quit);
        let app = crate::app::App::new(Some(path));
        assert_eq!((app.doc.cursor.line, app.doc.cursor.col), (2, 1));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod rain_color_menu_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn swatches_pick_by_mouse_and_by_keyboard() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-rain-menu-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = crate::app::App::new(None);
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        app.open_menu(4, false);
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer().clone();
        let row = |r: u16| (0..100).map(|x| buf[(x, r)].symbol().to_string()).collect::<String>();
        let rows: Vec<String> = (0..22).map(row).collect();
        if std::env::var("SHOW").is_ok() {
            println!("{}", rows.join("\n"));
        }
        let default_row = rows.iter().position(|r| r.contains("✓ Default")).expect("Default is ticked");
        assert!(rows[default_row - 1].contains("[ Rain Color ]"));
        assert!(rows[default_row + 1].trim_matches(|c| c == ' ' || c == '│').is_empty(), "a blank row after Default");
        let y = default_row as u16 + 3;
        let x = rows[y as usize].chars().position(|c| c == '█').unwrap() as u16 + 6;
        let down = MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column: x, row: y, modifiers: KeyModifiers::NONE };
        app.on_mouse(down);
        assert_eq!(app.backdrop.matrix_color, crate::bg::RAIN_COLORS[1][2]);
        assert!(app.menu.is_some(), "the menu stays open to try another");
        let key = |app: &mut crate::app::App, c: KeyCode| app.on_key(KeyEvent::new(c, KeyModifiers::NONE));
        app.menu.as_mut().unwrap().hover = Some(app.menu.as_ref().unwrap().items.iter().position(|i| i.label == "Default").unwrap());
        key(&mut app, KeyCode::Down);
        key(&mut app, KeyCode::Right);
        key(&mut app, KeyCode::Right);
        key(&mut app, KeyCode::Enter);
        assert_eq!(app.backdrop.matrix_color, crate::bg::RAIN_COLORS[0][2]);
        assert_eq!(app.menu.as_ref().map(|m| m.index), Some(4), "←/→ on a swatch row don't switch menus");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod rain_gutter_tests {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn rain_falls_in_the_line_number_column_and_numbers_stay_clear() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-gutter-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = crate::app::App::new(None);
        app.doc.lines = (1..=12).map(|n| format!("line {n}")).collect();
        app.backdrop.kind = crate::bg::Kind::Matrix;
        let mut term = Terminal::new(TestBackend::new(60, 16)).unwrap();
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        let gutter = app.layout.gutter;
        let mut rain_in_gutter = false;
        for _ in 0..240 {
            app.backdrop.advance(1.0 / 24.0);
            app.layer_key = None;
            term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
            let buf = term.backend().buffer();
            for y in app.layout.edit.y..app.layout.edit.y + app.layout.edit.height {
                let row: String = (0..gutter).map(|x| buf[(x, y)].symbol().to_string()).collect();
                let digits = row.trim();
                let n = (y - app.layout.edit.y + 1).to_string();
                if let Some(at) = row.rfind(&n) {
                    assert!(row[at + n.len()..].chars().all(|c| c == ' '), "row {y}: {row:?}");
                    assert!(at == 0 || row[..at].ends_with(' '), "row {y}: {row:?}");
                }
                if digits.chars().any(|c| !c.is_ascii_digit() && c != ' ') {
                    rain_in_gutter = true;
                }
            }
        }
        assert!(rain_in_gutter, "no rain ever fell in the line-number column");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod keeps_raining_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn rain_keeps_falling_while_typing() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-typing-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = crate::app::App::new(None);
        app.backdrop.kind = crate::bg::Kind::Matrix;
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(app.wait() <= crate::bg::FRAME, "the next rain frame is still due while typing");
        assert_eq!(app.theme.name, "MatrixEditor", "a new install starts on MatrixEditor");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod edge_space_tests {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn leading_and_trailing_spaces_show_the_background() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("edge-space-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = crate::app::App::new(None);
        app.line_numbers = false;
        let mut line = " ".repeat(60);
        line += "hello       world";
        line += &" ".repeat(20);
        app.doc.lines = vec![line; 20];
        for (kind, on) in [(crate::bg::Kind::Matrix, true), (crate::bg::Kind::Off, false)] {
            app.backdrop.kind = kind;
            let mut term = Terminal::new(TestBackend::new(110, 24)).unwrap();
            let (mut edge, mut middle, mut pad) = (false, false, false);
            for _ in 0..120 {
                app.backdrop.advance(1.0 / 24.0);
                app.layer_key = None;
                term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
                let buf = term.backend().buffer();
                let x0 = app.layout.text.x;
                for y in app.layout.text.y..app.layout.text.y + app.layout.text.height.min(20) {
                    let at = |c: u16| buf[(x0 + c, y)].symbol() != " ";
                    edge |= (0..57).chain(80..97).any(at);
                    pad |= (57..60).chain(77..80).any(at);
                    middle |= (65..72).any(at);
                }
            }
            assert_eq!(edge, on, "{kind:?}: background in the leading and trailing spaces");
            assert!(!middle, "{kind:?}: spaces between words stay solid");
            assert!(!pad, "{kind:?}: three solid cells either side of the text");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod caret_block_tests {
    use ratatui::backend::TestBackend;
    use ratatui::style::Color;
    use ratatui::Terminal;

    #[test]
    fn matrix_editor_paints_a_white_block() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("caret-block-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = crate::app::App::new(None);
        app.caret_shape = crate::app::CaretShape::Block;
        app.poke_caret();
        let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        let (x, y) = app.caret.expect("caret");
        assert!(app.caret_painted);
        assert_eq!(term.backend().buffer()[(x, y)].bg, Color::Rgb(255, 255, 255));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod menu_key_tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    use crate::app::{App, Mode, ABOUT_MENU};

    fn press(app: &mut App, code: KeyCode) {
        app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    #[test]
    fn arrows_reach_about_and_enter_opens_it() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("matrixeditor-about-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut app = App::new(None);
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        press(&mut app, KeyCode::F(2));
        press(&mut app, KeyCode::Left);
        assert_eq!(app.menu.as_ref().map(|m| m.index), Some(ABOUT_MENU));
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        press(&mut app, KeyCode::Right);
        assert_eq!(app.menu.as_ref().map(|m| m.index), Some(0));
        for _ in 0..ABOUT_MENU {
            press(&mut app, KeyCode::Right);
        }
        assert_eq!(app.menu.as_ref().map(|m| m.index), Some(ABOUT_MENU));
        press(&mut app, KeyCode::Up);
        assert_eq!(app.mode, Mode::Edit);
        press(&mut app, KeyCode::Enter);
        assert!(app.menu.is_none());
        assert_eq!(app.mode, Mode::About);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

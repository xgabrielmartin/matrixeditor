use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::domain::input::Input;
use crate::domain::text::{self, char_len};
use crate::platform::clipboard;

impl Input {
    pub(crate) fn key(&mut self, k: &KeyEvent) -> bool {
        let n = char_len(&self.text);
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let shift = k.modifiers.contains(KeyModifiers::SHIFT);
        match k.code {
            KeyCode::Char(c) if ctrl => match c.to_ascii_lowercase() {
                'a' => self.select_all(),
                'c' => clipboard::copy(&self.selected_text().unwrap_or_else(|| self.text.clone())),
                'x' => {
                    let t = self.selected_text().unwrap_or_else(|| {
                        self.select_all();
                        self.text.clone()
                    });
                    clipboard::copy(&t);
                    return self.delete_selection();
                }
                'v' => {
                    if let Some(t) = clipboard::paste() {
                        self.insert(t.lines().next().unwrap_or(""));
                        return true;
                    }
                }
                'u' => {
                    self.set("");
                    return true;
                }
                _ => {}
            },
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::ALT) => {
                self.insert(&c.to_string());
                return true;
            }
            KeyCode::Backspace | KeyCode::Delete if self.selection().is_some() => return self.delete_selection(),
            KeyCode::Backspace if self.cur > 0 => {
                self.anchor = None;
                let from = text::snap_left(&self.text, self.cur - 1);
                let (a, b) = (text::byte_at(&self.text, from), text::byte_at(&self.text, self.cur));
                self.text.replace_range(a..b, "");
                self.cur = from;
                return true;
            }
            KeyCode::Delete if self.cur < n => {
                self.anchor = None;
                let to = text::snap_right(&self.text, self.cur + 1);
                let (a, b) = (text::byte_at(&self.text, self.cur), text::byte_at(&self.text, to));
                self.text.replace_range(a..b, "");
                return true;
            }
            KeyCode::Left => match self.selection() {
                Some((a, _)) if !shift => self.move_to(a, false),
                _ => self.move_to(text::snap_left(&self.text, self.cur.saturating_sub(1)), shift),
            },
            KeyCode::Right => match self.selection() {
                Some((_, b)) if !shift => self.move_to(b, false),
                _ => self.move_to(text::snap_right(&self.text, self.cur + 1), shift),
            },
            KeyCode::Home => self.move_to(0, shift),
            KeyCode::End => self.move_to(n, shift),
            _ => {}
        }
        false
    }
}

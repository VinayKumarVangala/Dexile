//! In-memory adapters that record what the host asked for.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::{
    ClipboardAdapter, ClipboardCapabilities, InputAdapter, InputCapabilities, Key, PlatformError,
    PointerButton, Result, SystemAdapter,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEvent {
    Move {
        dx: i32,
        dy: i32,
    },
    Button {
        button: PointerButton,
        pressed: bool,
    },
    Scroll {
        dx: i32,
        dy: i32,
    },
    Text(String),
    Key {
        key: Key,
        pressed: bool,
    },
}

#[derive(Debug, Default)]
struct State {
    events: Vec<InputEvent>,
    clipboard: Option<String>,
    history: Option<Vec<String>>,
    failure: Option<PlatformError>,
}

/// Supports every operation and never touches the real computer.
#[derive(Debug, Default)]
pub struct FakePlatform(Mutex<State>);

impl FakePlatform {
    pub fn events(&self) -> Vec<InputEvent> {
        self.state().events.clone()
    }

    /// Makes every later operation fail, or work again with `None`.
    pub fn fail_with(&self, failure: Option<PlatformError>) {
        self.state().failure = failure;
    }

    pub fn set_history(&self, history: Option<Vec<String>>) {
        self.state().history = history;
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn working(&self) -> Result<MutexGuard<'_, State>> {
        let state = self.state();
        match &state.failure {
            Some(failure) => Err(failure.clone()),
            None => Ok(state),
        }
    }

    fn record(&self, event: InputEvent) -> Result<()> {
        self.working()?.events.push(event);
        Ok(())
    }
}

impl InputAdapter for FakePlatform {
    fn capabilities(&self) -> InputCapabilities {
        InputCapabilities {
            pointer_move: true,
            pointer_buttons: true,
            scroll: true,
            text: true,
            special_keys: true,
            media_keys: true,
        }
    }
    fn move_pointer(&self, dx: i32, dy: i32) -> Result<()> {
        self.record(InputEvent::Move { dx, dy })
    }
    fn set_button(&self, button: PointerButton, pressed: bool) -> Result<()> {
        self.record(InputEvent::Button { button, pressed })
    }
    fn scroll(&self, dx: i32, dy: i32) -> Result<()> {
        self.record(InputEvent::Scroll { dx, dy })
    }
    fn insert_text(&self, text: &str) -> Result<()> {
        self.record(InputEvent::Text(text.to_owned()))
    }
    fn set_key(&self, key: Key, pressed: bool) -> Result<()> {
        self.record(InputEvent::Key { key, pressed })
    }
}

impl ClipboardAdapter for FakePlatform {
    fn capabilities(&self) -> ClipboardCapabilities {
        ClipboardCapabilities {
            read_text: true,
            write_text: true,
        }
    }
    fn read_text(&self) -> Result<String> {
        self.working()?
            .clipboard
            .clone()
            .ok_or(PlatformError::ClipboardEmpty)
    }
    fn read_history(&self) -> Result<Option<Vec<String>>> {
        Ok(self.working()?.history.clone())
    }
    fn write_text(&self, text: &str) -> Result<()> {
        self.working()?.clipboard = Some(text.to_owned());
        Ok(())
    }
}

impl SystemAdapter for FakePlatform {
    fn os(&self) -> &'static str {
        "windows"
    }
    fn host_name(&self) -> String {
        "Test PC".to_owned()
    }
    fn protect(&self, secret: &[u8]) -> Result<Vec<u8>> {
        Ok(secret.iter().map(|b| b ^ 0x5a).collect())
    }
    fn unprotect(&self, protected: &[u8]) -> Result<Vec<u8>> {
        self.protect(protected)
    }
    fn untrusted_adapters(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }
    fn free_space(&self, _folder: &Path) -> Option<u64> {
        Some(1 << 30)
    }
    fn is_valid_file_name(&self, name: &str) -> bool {
        !name.contains(':')
    }
    fn mark_received(&self, _file: &Path) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_input_in_order() {
        let fake = FakePlatform::default();
        fake.set_key(Key::Ctrl, true).unwrap();
        fake.insert_text("é").unwrap();
        assert_eq!(
            fake.events(),
            [
                InputEvent::Key {
                    key: Key::Ctrl,
                    pressed: true
                },
                InputEvent::Text("é".into())
            ]
        );
    }

    #[test]
    fn failures_leave_no_trace() {
        let fake = FakePlatform::default();
        assert_eq!(fake.read_text(), Err(PlatformError::ClipboardEmpty));
        fake.fail_with(Some(PlatformError::ClipboardUnavailable));
        assert_eq!(
            fake.write_text("x"),
            Err(PlatformError::ClipboardUnavailable)
        );
        fake.fail_with(None);
        assert_eq!(fake.read_text(), Err(PlatformError::ClipboardEmpty));
        fake.write_text("x").unwrap();
        assert_eq!(fake.read_text().as_deref(), Ok("x"));
    }
}

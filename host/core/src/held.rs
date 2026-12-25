//! Input for one session. Whatever it holds down is released when it is dropped.

use std::sync::Arc;

use dexile_platform::{InputAdapter, Key, Modifier, Platform, PointerButton, Result};

use crate::protocol::{ButtonAction, KeyAction, KeyEvent};

pub struct HeldInput {
    platform: Arc<dyn Platform>,
    keys: Vec<Key>,
    buttons: Vec<PointerButton>,
}

impl HeldInput {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self {
            platform,
            keys: Vec::new(),
            buttons: Vec::new(),
        }
    }

    fn input(&self) -> &dyn InputAdapter {
        &*self.platform
    }

    pub fn move_pointer(&self, dx: i32, dy: i32) -> Result<()> {
        self.input().move_pointer(dx, dy)
    }

    pub fn scroll(&self, dx: i32, dy: i32) -> Result<()> {
        self.input().scroll(dx, dy)
    }

    pub fn insert_text(&self, text: &str) -> Result<()> {
        self.input().insert_text(text)
    }

    pub fn button(&mut self, button: PointerButton, action: ButtonAction) -> Result<()> {
        match action {
            ButtonAction::Press => self.press_button(button),
            ButtonAction::Release => self.release_button(button),
            ButtonAction::Click => self.click(button),
            ButtonAction::DoubleClick => {
                self.click(button)?;
                self.click(button)
            }
        }
    }

    pub fn key(&mut self, event: &KeyEvent) -> Result<()> {
        // Modifiers that the user already holds stay down afterwards.
        let added: Vec<Key> = event
            .modifiers
            .iter()
            .map(|modifier: &Modifier| Key::from(*modifier))
            .filter(|key| !self.keys.contains(key))
            .collect();
        let mut result = added.iter().try_for_each(|key| self.press_key(*key));
        if result.is_ok() {
            result = match event.action {
                KeyAction::Press => self.press_key(event.key),
                KeyAction::Release => self.release_key(event.key),
                KeyAction::Tap => {
                    let pressed = self.press_key(event.key);
                    let released = self.release_key(event.key);
                    pressed.and(released)
                }
            };
        }
        for key in added.iter().rev() {
            result = result.and(self.release_key(*key));
        }
        result
    }

    fn click(&mut self, button: PointerButton) -> Result<()> {
        let pressed = self.press_button(button);
        let released = self.release_button(button);
        pressed.and(released)
    }

    fn press_button(&mut self, button: PointerButton) -> Result<()> {
        if !self.buttons.contains(&button) {
            self.input().set_button(button, true)?;
            self.buttons.push(button);
        }
        Ok(())
    }

    fn release_button(&mut self, button: PointerButton) -> Result<()> {
        if self.buttons.contains(&button) {
            self.input().set_button(button, false)?;
            self.buttons.retain(|held| *held != button);
        }
        Ok(())
    }

    fn press_key(&mut self, key: Key) -> Result<()> {
        self.input().set_key(key, true)?;
        if !self.keys.contains(&key) {
            self.keys.push(key);
        }
        Ok(())
    }

    fn release_key(&mut self, key: Key) -> Result<()> {
        if self.keys.contains(&key) {
            self.input().set_key(key, false)?;
            self.keys.retain(|held| *held != key);
        }
        Ok(())
    }
}

impl Drop for HeldInput {
    fn drop(&mut self) {
        for key in self.keys.iter().rev() {
            if self.input().set_key(*key, false).is_err() {
                tracing::warn!("a held key could not be released");
            }
        }
        for button in &self.buttons {
            if self.input().set_button(*button, false).is_err() {
                tracing::warn!("a held button could not be released");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dexile_platform::testing::{FakePlatform, InputEvent};

    fn key(key: Key, pressed: bool) -> InputEvent {
        InputEvent::Key { key, pressed }
    }

    #[test]
    fn shortcut_wraps_the_key_in_modifiers() {
        let fake = Arc::new(FakePlatform::default());
        let mut held = HeldInput::new(fake.clone());
        held.key(&KeyEvent {
            key: Key::C,
            action: KeyAction::Tap,
            modifiers: vec![Modifier::Ctrl],
        })
        .unwrap();
        let expected = [
            key(Key::Ctrl, true),
            key(Key::C, true),
            key(Key::C, false),
            key(Key::Ctrl, false),
        ];
        assert_eq!(fake.events(), expected);
        drop(held);
        assert_eq!(fake.events().len(), 4, "nothing was left to release");
    }

    #[test]
    fn dropping_releases_everything_once() {
        let fake = Arc::new(FakePlatform::default());
        let mut held = HeldInput::new(fake.clone());
        held.button(PointerButton::Left, ButtonAction::Press)
            .unwrap();
        held.key(&KeyEvent {
            key: Key::Shift,
            action: KeyAction::Press,
            modifiers: vec![],
        })
        .unwrap();
        drop(held);
        let released = [
            key(Key::Shift, false),
            InputEvent::Button {
                button: PointerButton::Left,
                pressed: false,
            },
        ];
        assert_eq!(fake.events()[2..], released);
    }
}

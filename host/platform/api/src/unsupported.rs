use crate::{
    ClipboardAdapter, ClipboardCapabilities, InputAdapter, InputCapabilities, Key, PlatformError,
    PointerButton, Result,
};

/// Used where no adapter exists. It advertises nothing and refuses everything.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnsupportedPlatform;

impl InputAdapter for UnsupportedPlatform {
    fn capabilities(&self) -> InputCapabilities {
        InputCapabilities::default()
    }
    fn move_pointer(&self, _dx: i32, _dy: i32) -> Result<()> {
        Err(PlatformError::Unsupported)
    }
    fn set_button(&self, _button: PointerButton, _pressed: bool) -> Result<()> {
        Err(PlatformError::Unsupported)
    }
    fn scroll(&self, _dx: i32, _dy: i32) -> Result<()> {
        Err(PlatformError::Unsupported)
    }
    fn insert_text(&self, _text: &str) -> Result<()> {
        Err(PlatformError::Unsupported)
    }
    fn set_key(&self, _key: Key, _pressed: bool) -> Result<()> {
        Err(PlatformError::Unsupported)
    }
}

impl ClipboardAdapter for UnsupportedPlatform {
    fn capabilities(&self) -> ClipboardCapabilities {
        ClipboardCapabilities::default()
    }
    fn read_text(&self) -> Result<String> {
        Err(PlatformError::Unsupported)
    }
    fn write_text(&self, _text: &str) -> Result<()> {
        Err(PlatformError::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advertises_nothing_and_refuses_everything() {
        let platform = UnsupportedPlatform;
        let refused = Err(PlatformError::Unsupported);
        assert_eq!(
            InputAdapter::capabilities(&platform),
            InputCapabilities::default()
        );
        assert_eq!(
            ClipboardAdapter::capabilities(&platform),
            ClipboardCapabilities::default()
        );
        assert_eq!(platform.move_pointer(1, 1), refused);
        assert_eq!(platform.set_button(PointerButton::Left, true), refused);
        assert_eq!(platform.scroll(0, 120), refused);
        assert_eq!(platform.insert_text("a"), refused);
        assert_eq!(platform.set_key(Key::Enter, true), refused);
        assert_eq!(platform.write_text("a"), refused);
        assert_eq!(platform.read_text(), Err(PlatformError::Unsupported));
    }
}

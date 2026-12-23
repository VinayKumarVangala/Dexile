//! Interfaces that each operating system implements for the DEXILE host.
//!
//! Nothing here may refer to a specific operating system.

use std::path::Path;

mod input;
#[cfg(feature = "testing")]
pub mod testing;
mod unsupported;

pub use input::{Key, Modifier, PointerButton};
pub use unsupported::UnsupportedPlatform;

/// Why a platform operation did not happen.
///
/// Messages must never include clipboard content or typed text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlatformError {
    #[error("this operation is not supported on this platform")]
    Unsupported,
    #[error("the focused application does not accept remote input")]
    InputRestricted,
    #[error("the operating system rejected the input")]
    InputFailed,
    #[error("the clipboard is empty")]
    ClipboardEmpty,
    #[error("the clipboard does not contain text")]
    ClipboardUnsupportedFormat,
    #[error("the clipboard is in use or not accessible")]
    ClipboardUnavailable,
    #[error("the operating system could not protect or read a secret")]
    SecretStorage,
}

pub type Result<T> = std::result::Result<T, PlatformError>;

/// Input operations that work on this computer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputCapabilities {
    pub pointer_move: bool,
    pub pointer_buttons: bool,
    pub scroll: bool,
    pub text: bool,
    pub special_keys: bool,
    pub media_keys: bool,
}

/// Clipboard operations that work on this computer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClipboardCapabilities {
    pub read_text: bool,
    pub write_text: bool,
}

/// Sends pointer and keyboard input to the operating system.
///
/// `Ok` means that the operating system accepted the input.
pub trait InputAdapter: Send + Sync {
    fn capabilities(&self) -> InputCapabilities;
    /// Moves the pointer by a relative number of pixels.
    fn move_pointer(&self, dx: i32, dy: i32) -> Result<()>;
    fn set_button(&self, button: PointerButton, pressed: bool) -> Result<()>;
    /// Scrolls in units of 1/120 of a wheel notch. Positive is up and right.
    fn scroll(&self, dx: i32, dy: i32) -> Result<()>;
    /// Inserts Unicode text without depending on the keyboard layout.
    fn insert_text(&self, text: &str) -> Result<()>;
    fn set_key(&self, key: Key, pressed: bool) -> Result<()>;
}

/// Reads and writes the operating system clipboard, only when asked.
pub trait ClipboardAdapter: Send + Sync {
    fn capabilities(&self) -> ClipboardCapabilities;
    fn read_text(&self) -> Result<String>;
    /// Older text kept by the operating system, newest first, or `None` if it keeps none.
    fn read_history(&self) -> Result<Option<Vec<String>>> {
        Ok(None)
    }
    fn write_text(&self, text: &str) -> Result<()>;
}

/// Services from the operating system that are not input or clipboard.
pub trait SystemAdapter: Send + Sync {
    fn os(&self) -> &'static str;
    fn host_name(&self) -> String;
    /// Encrypts a secret so that only the current user can read it.
    fn protect(&self, secret: &[u8]) -> Result<Vec<u8>>;
    fn unprotect(&self, protected: &[u8]) -> Result<Vec<u8>>;
    /// Names of network adapters on networks that the user has not trusted.
    fn untrusted_adapters(&self) -> Result<Vec<String>>;
    fn free_space(&self, folder: &Path) -> Option<u64>;
    /// Whether a single file name is safe and storable on this platform.
    fn is_valid_file_name(&self, name: &str) -> bool;
    /// Marks a received file as coming from another computer.
    fn mark_received(&self, file: &Path) -> std::io::Result<()>;
}

/// Everything the host needs from one operating system.
pub trait Platform: InputAdapter + ClipboardAdapter + SystemAdapter {}
impl<T: InputAdapter + ClipboardAdapter + SystemAdapter> Platform for T {}

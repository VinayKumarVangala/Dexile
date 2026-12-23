use std::thread;

use arboard::{Clipboard, Error};
use dexile_platform::{ClipboardAdapter, ClipboardCapabilities, PlatformError, Result};
use windows::ApplicationModel::DataTransfer::{
    Clipboard as SystemClipboard, ClipboardHistoryItemsResultStatus, StandardDataFormats,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::DataExchange::CountClipboardFormats;

use crate::Windows;

fn convert(error: Error) -> PlatformError {
    match error {
        Error::ContentNotAvailable => {
            // SAFETY: takes no arguments and only reads a system counter.
            if unsafe { CountClipboardFormats() } == 0 {
                PlatformError::ClipboardEmpty
            } else {
                PlatformError::ClipboardUnsupportedFormat
            }
        }
        _ => PlatformError::ClipboardUnavailable,
    }
}

/// Reads the history on a thread of its own, because Windows allows it only in a single-threaded apartment.
fn history() -> Result<Option<Vec<String>>> {
    let work = || {
        // SAFETY: this new thread has not initialised COM, and nothing from it outlives the matching call.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        let texts = read_history();
        // SAFETY: matches the successful call above.
        unsafe { CoUninitialize() };
        texts
    };
    thread::Builder::new()
        .spawn(work)
        .ok()
        .and_then(|reader| reader.join().ok())
        .and_then(windows::core::Result::ok)
        .ok_or(PlatformError::ClipboardUnavailable)
}

/// Reads the text in the history that Windows shows with Win+V.
fn read_history() -> windows::core::Result<Option<Vec<String>>> {
    if !SystemClipboard::IsHistoryEnabled()? {
        return Ok(None);
    }
    let result = SystemClipboard::GetHistoryItemsAsync()?.join()?;
    if result.Status()? != ClipboardHistoryItemsResultStatus::Success {
        return Ok(None);
    }
    let format = StandardDataFormats::Text()?;
    let mut texts = Vec::new();
    for item in result.Items()? {
        let content = item.Content()?;
        if content.Contains(&format)? {
            texts.push(content.GetTextAsync()?.join()?.to_string_lossy());
        }
    }
    Ok(Some(texts))
}

impl ClipboardAdapter for Windows {
    fn capabilities(&self) -> ClipboardCapabilities {
        ClipboardCapabilities {
            read_text: true,
            write_text: true,
        }
    }
    fn read_text(&self) -> Result<String> {
        Clipboard::new()
            .and_then(|mut clipboard| clipboard.get_text())
            .map_err(convert)
    }
    fn read_history(&self) -> Result<Option<Vec<String>>> {
        history()
    }
    fn write_text(&self, text: &str) -> Result<()> {
        Clipboard::new()
            .and_then(|mut clipboard| clipboard.set_text(text))
            .map_err(convert)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints only counts, never the content.
    #[test]
    #[ignore = "reads the real clipboard history"]
    fn reads_the_history() {
        let history = history().unwrap();
        println!("text items: {:?}", history.map(|items| items.len()));
    }
}

use std::mem::size_of;

use dexile_platform::{InputAdapter, InputCapabilities, Key, PlatformError, PointerButton, Result};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND, POINT},
    Security::{
        GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
        TOKEN_QUERY, TokenIntegrityLevel,
    },
    System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{
            GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, WindowFromPoint,
        },
    },
};

use crate::Windows;

fn send(inputs: &[INPUT]) -> Result<()> {
    // SAFETY: the slice is valid and the size matches its element type.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(PlatformError::InputFailed)
    }
}

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    let mi = MOUSEINPUT {
        dx,
        dy,
        mouseData: data as u32,
        dwFlags: flags,
        ..Default::default()
    };
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi },
    }
}

fn keyboard(key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let ki = KEYBDINPUT {
        wVk: key,
        wScan: scan,
        dwFlags: flags,
        ..Default::default()
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}

fn virtual_key(key: VIRTUAL_KEY, extended: bool, pressed: bool) -> INPUT {
    // SAFETY: a pure lookup in the active keyboard layout.
    let scan = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) } as u16;
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !pressed {
        flags |= KEYEVENTF_KEYUP;
    }
    keyboard(key, scan, flags)
}

/// The Windows key code, and whether it is on the extended part of a keyboard.
fn code(key: Key) -> (VIRTUAL_KEY, bool) {
    let plain = |key| (key, false);
    let extended = |key| (key, true);
    match key {
        Key::Enter => plain(VK_RETURN),
        Key::Backspace => plain(VK_BACK),
        Key::Tab => plain(VK_TAB),
        Key::Escape => plain(VK_ESCAPE),
        Key::Space => plain(VK_SPACE),
        Key::Delete => extended(VK_DELETE),
        Key::Insert => extended(VK_INSERT),
        Key::ArrowUp => extended(VK_UP),
        Key::ArrowDown => extended(VK_DOWN),
        Key::ArrowLeft => extended(VK_LEFT),
        Key::ArrowRight => extended(VK_RIGHT),
        Key::Home => extended(VK_HOME),
        Key::End => extended(VK_END),
        Key::PageUp => extended(VK_PRIOR),
        Key::PageDown => extended(VK_NEXT),
        Key::Ctrl => plain(VK_LCONTROL),
        Key::Alt => plain(VK_LMENU),
        Key::Shift => plain(VK_LSHIFT),
        Key::Meta => extended(VK_LWIN),
        Key::MediaPlayPause => extended(VK_MEDIA_PLAY_PAUSE),
        Key::MediaNext => extended(VK_MEDIA_NEXT_TRACK),
        Key::MediaPrevious => extended(VK_MEDIA_PREV_TRACK),
        Key::VolumeUp => extended(VK_VOLUME_UP),
        Key::VolumeDown => extended(VK_VOLUME_DOWN),
        Key::VolumeMute => extended(VK_VOLUME_MUTE),
        Key::F1 => plain(VK_F1),
        Key::F2 => plain(VK_F2),
        Key::F3 => plain(VK_F3),
        Key::F4 => plain(VK_F4),
        Key::F5 => plain(VK_F5),
        Key::F6 => plain(VK_F6),
        Key::F7 => plain(VK_F7),
        Key::F8 => plain(VK_F8),
        Key::F9 => plain(VK_F9),
        Key::F10 => plain(VK_F10),
        Key::F11 => plain(VK_F11),
        Key::F12 => plain(VK_F12),
        Key::A => plain(VK_A),
        Key::B => plain(VK_B),
        Key::C => plain(VK_C),
        Key::D => plain(VK_D),
        Key::E => plain(VK_E),
        Key::F => plain(VK_F),
        Key::G => plain(VK_G),
        Key::H => plain(VK_H),
        Key::I => plain(VK_I),
        Key::J => plain(VK_J),
        Key::K => plain(VK_K),
        Key::L => plain(VK_L),
        Key::M => plain(VK_M),
        Key::N => plain(VK_N),
        Key::O => plain(VK_O),
        Key::P => plain(VK_P),
        Key::Q => plain(VK_Q),
        Key::R => plain(VK_R),
        Key::S => plain(VK_S),
        Key::T => plain(VK_T),
        Key::U => plain(VK_U),
        Key::V => plain(VK_V),
        Key::W => plain(VK_W),
        Key::X => plain(VK_X),
        Key::Y => plain(VK_Y),
        Key::Z => plain(VK_Z),
        Key::Digit0 => plain(VK_0),
        Key::Digit1 => plain(VK_1),
        Key::Digit2 => plain(VK_2),
        Key::Digit3 => plain(VK_3),
        Key::Digit4 => plain(VK_4),
        Key::Digit5 => plain(VK_5),
        Key::Digit6 => plain(VK_6),
        Key::Digit7 => plain(VK_7),
        Key::Digit8 => plain(VK_8),
        Key::Digit9 => plain(VK_9),
    }
}

/// Closes a process or token handle when dropped.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: this type is the only owner of the handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The integrity level of a process. Windows blocks input to higher levels.
fn integrity(process: HANDLE) -> windows::core::Result<u32> {
    // The label is followed by a SID, so leave room and keep it aligned.
    let mut buffer = [0_u64; 16];
    let mut used = 0;
    // SAFETY: the buffer outlives the calls, its size is passed correctly, and
    // Windows returns a valid SID inside it with at least one sub-authority.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token)?;
        let token = Handle(token);
        GetTokenInformation(
            token.0,
            TokenIntegrityLevel,
            Some(buffer.as_mut_ptr().cast()),
            size_of_val(&buffer) as u32,
            &mut used,
        )?;
        let label = &*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
        let last = *GetSidSubAuthorityCount(label.Label.Sid) - 1;
        Ok(*GetSidSubAuthority(label.Label.Sid, u32::from(last)))
    }
}

/// Windows silently discards input for elevated windows, so check first.
fn check_accepts_input(window: HWND) -> Result<()> {
    let mut id = 0;
    // SAFETY: an invalid window gives zero, which is handled below.
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    if id == 0 {
        return Ok(());
    }
    // SAFETY: the returned handle is owned by `Handle`; the current process
    // handle is a constant that needs no closing.
    let (target, own) = unsafe {
        let target = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).map(Handle);
        (
            target.and_then(|process| integrity(process.0)),
            integrity(GetCurrentProcess()),
        )
    };
    match (target, own) {
        (Ok(target), Ok(own)) if target <= own => Ok(()),
        // Refused access also means that the target is more privileged.
        _ => Err(PlatformError::InputRestricted),
    }
}

fn check_keyboard_target() -> Result<()> {
    // SAFETY: takes no arguments and may return a null window.
    check_accepts_input(unsafe { GetForegroundWindow() })
}

fn check_pointer_target() -> Result<()> {
    let mut point = POINT::default();
    // SAFETY: `point` is valid for writing.
    let window = unsafe {
        GetCursorPos(&mut point).map_err(|_| PlatformError::InputRestricted)?;
        WindowFromPoint(point)
    };
    check_accepts_input(window)
}

impl InputAdapter for Windows {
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
        send(&[mouse(dx, dy, 0, MOUSEEVENTF_MOVE)])
    }

    fn set_button(&self, button: PointerButton, pressed: bool) -> Result<()> {
        // A release is always sent, so that nothing stays held.
        if pressed {
            check_pointer_target()?;
        }
        let flags = match (button, pressed) {
            (PointerButton::Left, true) => MOUSEEVENTF_LEFTDOWN,
            (PointerButton::Left, false) => MOUSEEVENTF_LEFTUP,
            (PointerButton::Right, true) => MOUSEEVENTF_RIGHTDOWN,
            (PointerButton::Right, false) => MOUSEEVENTF_RIGHTUP,
            (PointerButton::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
            (PointerButton::Middle, false) => MOUSEEVENTF_MIDDLEUP,
        };
        send(&[mouse(0, 0, 0, flags)])
    }

    fn scroll(&self, dx: i32, dy: i32) -> Result<()> {
        if dy != 0 {
            send(&[mouse(0, 0, dy, MOUSEEVENTF_WHEEL)])?;
        }
        if dx != 0 {
            send(&[mouse(0, 0, dx, MOUSEEVENTF_HWHEEL)])?;
        }
        Ok(())
    }

    fn insert_text(&self, text: &str) -> Result<()> {
        check_keyboard_target()?;
        let mut inputs = Vec::with_capacity(text.len() * 2);
        for unit in text.encode_utf16() {
            let special = match unit {
                0x0a => Some(VK_RETURN),
                0x09 => Some(VK_TAB),
                _ => None,
            };
            if let Some(key) = special {
                inputs.extend([
                    virtual_key(key, false, true),
                    virtual_key(key, false, false),
                ]);
            } else {
                let none = VIRTUAL_KEY(0);
                inputs.push(keyboard(none, unit, KEYEVENTF_UNICODE));
                inputs.push(keyboard(none, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
            }
        }
        send(&inputs)
    }

    fn set_key(&self, key: Key, pressed: bool) -> Result<()> {
        let (code, extended) = code(key);
        let is_media = matches!(
            key,
            Key::MediaPlayPause
                | Key::MediaNext
                | Key::MediaPrevious
                | Key::VolumeUp
                | Key::VolumeDown
                | Key::VolumeMute
        );
        if pressed && !is_media {
            check_keyboard_target()?;
        }
        send(&[virtual_key(code, extended, pressed)])
    }
}

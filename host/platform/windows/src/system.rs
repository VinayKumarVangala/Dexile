use std::{env, fs, io, os::windows::ffi::OsStrExt, path::Path, ptr, slice};

use dexile_platform::{PlatformError, Result, SystemAdapter};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Networking::NetworkListManager::{
            INetworkListManager, NLM_NETWORK_CATEGORY_PUBLIC, NetworkListManager,
        },
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    },
    core::PCWSTR,
};

use crate::Windows;

fn blob(data: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
    let length = u32::try_from(data.len()).map_err(|_| PlatformError::SecretStorage)?;
    Ok(CRYPT_INTEGER_BLOB {
        cbData: length,
        pbData: data.as_ptr().cast_mut(),
    })
}

/// Copies and frees a result that Windows allocated.
///
/// # Safety
/// `output` must come from a successful data protection call.
unsafe fn take(output: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        let data = slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        ptr::write_bytes(output.pbData, 0, output.cbData as usize);
        LocalFree(Some(HLOCAL(output.pbData.cast())));
        data
    }
}

fn public_adapters() -> windows::core::Result<Vec<String>> {
    let mut adapters = Vec::new();
    // SAFETY: standard COM calls on this thread. A thread that already uses
    // another COM mode reports an error here, which does not affect the rest.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let manager: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL)?;
        let connections = manager.GetNetworkConnections()?;
        loop {
            let mut next = [None];
            let mut count = 0;
            connections.Next(&mut next, Some(&mut count))?;
            let Some(connection) = next[0].take().filter(|_| count == 1) else {
                break;
            };
            if connection.GetNetwork()?.GetCategory()? == NLM_NETWORK_CATEGORY_PUBLIC {
                adapters.push(format!("{{{:?}}}", connection.GetAdapterId()?));
            }
        }
    }
    Ok(adapters)
}

impl SystemAdapter for Windows {
    fn os(&self) -> &'static str {
        "windows"
    }

    fn host_name(&self) -> String {
        env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".to_owned())
    }

    fn protect(&self, secret: &[u8]) -> Result<Vec<u8>> {
        let input = blob(secret)?;
        let mut output = CRYPT_INTEGER_BLOB::default();
        // SAFETY: both structures are valid for the call, which does not
        // change the input.
        unsafe {
            let flags = CRYPTPROTECT_UI_FORBIDDEN;
            CryptProtectData(&input, None, None, None, None, flags, &mut output)
                .map_err(|_| PlatformError::SecretStorage)?;
            Ok(take(output))
        }
    }

    fn unprotect(&self, protected: &[u8]) -> Result<Vec<u8>> {
        let input = blob(protected)?;
        let mut output = CRYPT_INTEGER_BLOB::default();
        // SAFETY: as in `protect`.
        unsafe {
            let flags = CRYPTPROTECT_UI_FORBIDDEN;
            CryptUnprotectData(&input, None, None, None, None, flags, &mut output)
                .map_err(|_| PlatformError::SecretStorage)?;
            Ok(take(output))
        }
    }

    fn untrusted_adapters(&self) -> Result<Vec<String>> {
        public_adapters().map_err(|_| PlatformError::Unsupported)
    }

    fn free_space(&self, folder: &Path) -> Option<u64> {
        let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
        let mut free = 0;
        // SAFETY: the path ends with zero and `free` is valid for writing.
        unsafe { GetDiskFreeSpaceExW(PCWSTR(path.as_ptr()), Some(&mut free), None, None) }.ok()?;
        Some(free)
    }

    fn is_valid_file_name(&self, name: &str) -> bool {
        let stem = name
            .split('.')
            .next()
            .unwrap_or_default()
            .trim_end()
            .to_uppercase();
        let numbered = |prefix: &str| {
            stem.strip_prefix(prefix).is_some_and(|rest| {
                let mut rest = rest.chars();
                rest.next()
                    .is_some_and(|c| c.is_ascii_digit() || "¹²³".contains(c))
                    && rest.next().is_none()
            })
        };
        let device = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str())
            || numbered("COM")
            || numbered("LPT");
        !name.is_empty()
            && !device
            && !name.ends_with(['.', ' '])
            && !name.starts_with(' ')
            && !name.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c))
    }

    fn mark_received(&self, file: &Path) -> io::Result<()> {
        let mut stream = file.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_names_that_windows_treats_specially() {
        let bad = [
            "",
            "con",
            "CON.txt",
            "nul.tar.gz",
            "COM1",
            "lpt9.txt",
            "COM¹",
            "a:b",
            "a:$DATA",
            "a.",
            "a ",
            " a",
            "a?b",
            "a/b",
            "a\\b",
            "a\u{7}b",
            "con .txt",
        ];
        for name in bad {
            assert!(!Windows.is_valid_file_name(name), "{name:?}");
        }
        for name in [
            "a.txt",
            "console.txt",
            "com10",
            ".profile",
            "फोटो 1.jpg",
            "a..b",
        ] {
            assert!(Windows.is_valid_file_name(name), "{name:?}");
        }
    }

    #[test]
    fn protected_secrets_round_trip() {
        let protected = Windows.protect(b"secret").unwrap();
        assert!(!protected.windows(6).any(|part| part == b"secret"));
        assert_eq!(Windows.unprotect(&protected).unwrap(), b"secret");
        assert_eq!(
            Windows.unprotect(b"damaged"),
            Err(PlatformError::SecretStorage)
        );
    }

    #[test]
    fn reads_network_trust_and_free_space() {
        for name in Windows.untrusted_adapters().unwrap() {
            assert!(
                name.starts_with('{') && name.ends_with('}') && name.len() == 38,
                "{name}"
            );
        }
        assert!(Windows.free_space(&env::temp_dir()).unwrap() > 0);
    }
}

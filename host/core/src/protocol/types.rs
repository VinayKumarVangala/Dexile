//! Validated values. Holding one of these means its checks have passed.

use std::fmt;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use dexile_platform::PlatformError;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// Fixed-length binary data, written as base64url. `Debug` hides the value
/// because it may be a token or ticket.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bytes<const N: usize>(pub [u8; N]);

pub type OpaqueId = Bytes<16>;
pub type Bytes32 = Bytes<32>;
pub type Signature = Bytes<64>;

impl<const N: usize> fmt::Debug for Bytes<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{N} bytes>")
    }
}

impl<const N: usize> Serialize for Bytes<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&URL_SAFE_NO_PAD.encode(self.0))
    }
}

impl<'de, const N: usize> Deserialize<'de> for Bytes<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        URL_SAFE_NO_PAD
            .decode(text)
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .map(Self)
            .ok_or_else(|| D::Error::custom("invalid binary value"))
    }
}

/// An uncompressed P-256 point. This checks its form, not that it is on the
/// curve; signature verification does that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Bytes<65>")]
pub struct PublicKey(Bytes<65>);

impl PublicKey {
    pub fn as_bytes(&self) -> &[u8; 65] {
        &self.0.0
    }
}

impl TryFrom<Bytes<65>> for PublicKey {
    type Error = &'static str;
    fn try_from(value: Bytes<65>) -> Result<Self, Self::Error> {
        if value.0[0] == 4 {
            Ok(Self(value))
        } else {
            Err("invalid public key")
        }
    }
}

/// Defines a string that is checked when created and hidden from `Debug`.
macro_rules! checked_string {
    ($(#[$meta:meta])* $name:ident, $check:expr) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(try_from = "String")]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = &'static str;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                let check: fn(&str) -> bool = $check;
                if check(&value) {
                    Ok(Self(value))
                } else {
                    Err(concat!("invalid ", stringify!($name)))
                }
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "<{} bytes of text>", self.0.len())
            }
        }
    };
}

fn length_within(text: &str, max: usize) -> bool {
    !text.is_empty() && text.chars().nth(max).is_none()
}

fn has_control(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_control())
}

fn is_token(text: &str, extra: &[u8]) -> bool {
    length_within(text, 64)
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
}

checked_string!(
    /// Matches a reply to its request.
    RequestId,
    |s| is_token(s, b"_-")
);
checked_string!(VersionString, |s| is_token(s, b".+-"));
checked_string!(DisplayName, |s| length_within(s, 64) && !has_control(s));
checked_string!(
    /// A single file name, never a path. Platform code applies further checks.
    FileName,
    |s| {
        length_within(s, 255)
            && !has_control(s)
            && !s.contains(['/', '\\'])
            && s != "."
            && s != ".."
    }
);
checked_string!(
    /// Text to type. Line feed and tab are the only control characters.
    KeyboardText,
    |s| {
        length_within(s, 4096)
            && !s
                .chars()
                .any(|c| c.is_ascii_control() && c != '\n' && c != '\t')
    }
);
checked_string!(
    /// Clipboard text, limited in bytes as well as characters.
    ClipboardText,
    |s| !s.is_empty() && s.len() <= 262_144
);
checked_string!(ErrorText, |s| length_within(s, 512));

/// A whole number within fixed limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Bounded<const MIN: i64, const MAX: i64>(i64);

impl<const MIN: i64, const MAX: i64> Bounded<MIN, MAX> {
    pub fn new(value: i64) -> Option<Self> {
        (MIN..=MAX).contains(&value).then_some(Self(value))
    }
    pub fn get(self) -> i64 {
        self.0
    }
}

impl<'de, const MIN: i64, const MAX: i64> Deserialize<'de> for Bounded<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(i64::deserialize(deserializer)?)
            .ok_or_else(|| D::Error::custom("number out of range"))
    }
}

pub type PointerDelta = Bounded<-4096, 4096>;
pub type ScrollDelta = Bounded<-1200, 1200>;
/// Largest value that JavaScript clients can represent exactly.
pub type ByteCount = Bounded<0, 9_007_199_254_740_991>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    UnsupportedVersion,
    InvalidMessage,
    MessageTooLarge,
    RateLimited,
    NotAuthenticated,
    PermissionDenied,
    SessionExpired,
    SessionBusy,
    AuthenticationFailed,
    PairingNotActive,
    PairingBusy,
    PairingExpired,
    PairingRejected,
    UnsupportedCapability,
    InputRestricted,
    InputFailed,
    ClipboardEmpty,
    ClipboardUnsupportedFormat,
    ClipboardTooLarge,
    ClipboardUnavailable,
    FileNotFound,
    FileConflict,
    FileTooLarge,
    InvalidFileName,
    InsufficientSpace,
    TransferNotFound,
    TransferInterrupted,
    InternalError,
}

impl From<PlatformError> for ErrorCode {
    fn from(error: PlatformError) -> Self {
        match error {
            PlatformError::Unsupported => Self::UnsupportedCapability,
            PlatformError::InputRestricted => Self::InputRestricted,
            PlatformError::InputFailed => Self::InputFailed,
            PlatformError::ClipboardEmpty => Self::ClipboardEmpty,
            PlatformError::ClipboardUnsupportedFormat => Self::ClipboardUnsupportedFormat,
            PlatformError::ClipboardUnavailable => Self::ClipboardUnavailable,
            PlatformError::SecretStorage => Self::InternalError,
        }
    }
}

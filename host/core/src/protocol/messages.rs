//! Message payloads, one type for each distinct shape.

use dexile_platform::{Key, Modifier, PointerButton};
use serde::{Deserialize, Deserializer, Serialize};

use super::types::*;

/// Defines payload structs that reject unknown fields.
macro_rules! payloads {
    ($($name:ident { $($(#[$meta:meta])* $field:ident: $type:ty),* $(,)? })*) => {$(
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $($(#[$meta])* pub $field: $type),* }
    )*};
}

/// Defines enums written in `snake_case`.
macro_rules! choices {
    ($($name:ident { $($variant:ident),* })*) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),* }
    )*};
}

choices! {
    ClientKind { Android, Web, Cli }
    HostOs { Windows, Linux, Macos }
    CloseReason { User, Replaced, Revoked, Timeout, Shutdown }
    PairingMethod { Qr, Code, Open }
    ButtonAction { Press, Release, Click, DoubleClick }
    KeyAction { Tap, Press, Release }
    ClipboardResult { Written }
    ConflictPolicy { Fail, Rename, Replace }
}

payloads! {
    Empty {}

    Hello {
        #[serde(deserialize_with = "versions")]
        supported_versions: Vec<u16>,
        client_kind: ClientKind,
        client_name: DisplayName,
        client_version: VersionString,
    }
    HelloAck { version: ProtocolVersion, host_fingerprint: Bytes32, challenge: Bytes32 }
    SessionStart { device_id: OpaqueId, signature: Signature }
    SessionReady {
        session_id: OpaqueId,
        heartbeat_interval_ms: Bounded<500, 60_000>,
        timeout_ms: Bounded<1_000, 180_000>,
    }
    SessionClose { reason: CloseReason }
    HostInfo { name: DisplayName, os: HostOs, version: VersionString }
    Limits {
        max_text_chars: Bounded<1, 4_096>,
        max_clipboard_bytes: Bounded<1, 262_144>,
        max_file_bytes: ByteCount,
    }
    Capabilities {
        protocol_version: ProtocolVersion,
        host: HostInfo,
        flags: CapabilityFlags,
        limits: Limits,
    }
    CapabilityFlags {
        #[serde(rename = "input.pointer_move")] pointer_move: bool,
        #[serde(rename = "input.pointer_buttons")] pointer_buttons: bool,
        #[serde(rename = "input.scroll")] scroll: bool,
        #[serde(rename = "input.text")] text: bool,
        #[serde(rename = "input.special_keys")] special_keys: bool,
        #[serde(rename = "clipboard.read_text")] clipboard_read_text: bool,
        #[serde(rename = "clipboard.write_text")] clipboard_write_text: bool,
        #[serde(rename = "files.upload")] files_upload: bool,
        #[serde(rename = "files.download")] files_download: bool,
        #[serde(rename = "files.cancel")] files_cancel: bool,
        #[serde(rename = "presentation.controls")] presentation_controls: bool,
        #[serde(rename = "media.controls")] media_controls: bool,
    }

    PairingCommit { commitment: Bytes32 }
    PairingNonce { client_nonce: Bytes32 }
    PairingChallenge { host_nonce: Bytes32 }
    PairingComplete { device_id: OpaqueId }

    PointerMove { dx: PointerDelta, dy: PointerDelta }
    PointerButtonEvent { button: PointerButton, action: ButtonAction }
    PointerScroll { dx: ScrollDelta, dy: ScrollDelta }
    TypeText { text: KeyboardText }
    KeyEvent {
        key: Key,
        action: KeyAction,
        #[serde(deserialize_with = "modifiers")]
        modifiers: Vec<Modifier>,
    }

    ClipboardContent { text: ClipboardText }
    ClipboardList {
        #[serde(deserialize_with = "clipboard_items")]
        items: Vec<ClipboardText>,
        omitted: Bounded<0, 1000>,
        history: bool,
    }
    ClipboardStatus { result: ClipboardResult }

    OfferedFile { file_id: OpaqueId, name: FileName, size: ByteCount }
    TransferListResult {
        #[serde(deserialize_with = "file_list")]
        files: Vec<OfferedFile>,
    }
    TransferOffer { name: FileName, size: ByteCount, conflict: ConflictPolicy }
    TransferRequest { file_id: OpaqueId }
    TransferAccept { transfer_id: OpaqueId, ticket: Bytes32, name: FileName, size: ByteCount }
    TransferBytes { transfer_id: OpaqueId, bytes: ByteCount }
    TransferRef { transfer_id: OpaqueId }

    ErrorReply {
        code: ErrorCode,
        message: ErrorText,
        retryable: bool,
        #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
        transfer_id: Option<OpaqueId>,
    }
}

/// Limits for a whole clipboard list.
pub const MAX_CLIPBOARD_ITEMS: usize = 50;
pub const MAX_CLIPBOARD_BYTES: usize = 262_144;

pub type ProtocolVersion = Bounded<1, 1>;

/// A pairing request. `token_proof` is present exactly when `method` is `Qr`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawPairingBegin")]
pub struct PairingBegin {
    pub method: PairingMethod,
    pub device_name: DisplayName,
    pub device_public_key: PublicKey,
    pub signature: Signature,
    #[serde(skip_serializing_if = "Option::is_none")]
    token_proof: Option<Bytes32>,
}

impl PairingBegin {
    /// The QR token proof, or `None` for the other methods.
    pub fn token_proof(&self) -> Option<&Bytes32> {
        self.token_proof.as_ref()
    }
}

payloads! {
    RawPairingBegin {
        method: PairingMethod,
        device_name: DisplayName,
        device_public_key: PublicKey,
        signature: Signature,
        #[serde(default, deserialize_with = "present")]
        token_proof: Option<Bytes32>,
    }
}

impl TryFrom<RawPairingBegin> for PairingBegin {
    type Error = &'static str;
    fn try_from(raw: RawPairingBegin) -> Result<Self, Self::Error> {
        if (raw.method == PairingMethod::Qr) != raw.token_proof.is_some() {
            return Err("token_proof does not fit the pairing method");
        }
        Ok(Self {
            method: raw.method,
            device_name: raw.device_name,
            device_public_key: raw.device_public_key,
            signature: raw.signature,
            token_proof: raw.token_proof,
        })
    }
}

/// Reads an optional field that may be absent but not `null`.
pub(super) fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

fn unique_list<'de, D, T>(deserializer: D, min: usize, max: usize) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + PartialEq,
{
    let items = Vec::<T>::deserialize(deserializer)?;
    let unique = || {
        items
            .iter()
            .enumerate()
            .all(|(i, item)| !items[..i].contains(item))
    };
    if (min..=max).contains(&items.len()) && unique() {
        Ok(items)
    } else {
        Err(serde::de::Error::custom("invalid list"))
    }
}

fn versions<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u16>, D::Error> {
    let versions = unique_list(deserializer, 1, 16)?;
    if versions.contains(&0) {
        return Err(serde::de::Error::custom("invalid version"));
    }
    Ok(versions)
}

fn modifiers<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Modifier>, D::Error> {
    unique_list(deserializer, 0, 4)
}

fn clipboard_items<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<ClipboardText>, D::Error> {
    let items = Vec::<ClipboardText>::deserialize(deserializer)?;
    let bytes: usize = items.iter().map(|text| text.as_str().len()).sum();
    if items.is_empty() || items.len() > MAX_CLIPBOARD_ITEMS || bytes > MAX_CLIPBOARD_BYTES {
        return Err(serde::de::Error::custom("clipboard list out of range"));
    }
    Ok(items)
}

fn file_list<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<OfferedFile>, D::Error> {
    let files = Vec::<OfferedFile>::deserialize(deserializer)?;
    if files.len() > 1000 {
        return Err(serde::de::Error::custom("too many files"));
    }
    Ok(files)
}

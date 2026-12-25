//! The outer message format and routing by message type.

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::{VERSION, messages::*, types::*};

/// Why an inbound message was refused. It never quotes the message, because
/// that could put typed text or tokens in a log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("message is too large")]
    TooLarge,
    #[error("message is not a valid envelope")]
    InvalidEnvelope,
    #[error("protocol version is not supported")]
    UnsupportedVersion,
    #[error("message type is unknown")]
    UnknownType,
    #[error("{0} has a missing or unexpected request identifier")]
    InvalidCorrelation(&'static str),
    #[error("{0} has an invalid payload")]
    InvalidPayload(&'static str),
}

impl From<ParseError> for ErrorCode {
    fn from(error: ParseError) -> Self {
        match error {
            ParseError::TooLarge => Self::MessageTooLarge,
            ParseError::UnsupportedVersion => Self::UnsupportedVersion,
            _ => Self::InvalidMessage,
        }
    }
}

/// A message and the identifier that links requests to replies. The identifier
/// is `id` on client messages and `re` on host messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope<M> {
    pub correlation: Option<RequestId>,
    pub message: M,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inbound<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default, deserialize_with = "present")]
    id: Option<RequestId>,
    #[serde(default, deserialize_with = "present")]
    re: Option<RequestId>,
    #[serde(borrow)]
    payload: &'a RawValue,
}

#[derive(Serialize)]
struct Outbound<'a, P> {
    v: u16,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<&'a RequestId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    re: Option<&'a RequestId>,
    payload: &'a P,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Correlation {
    Required,
    Optional,
    None,
}

/// Serde also accepts arrays for structs, but the protocol allows only objects.
fn is_object(json: &str) -> bool {
    json.trim_start().starts_with('{')
}

fn parse_inbound(text: &str, max_bytes: usize) -> Result<Inbound<'_>, ParseError> {
    if text.len() > max_bytes {
        return Err(ParseError::TooLarge);
    }
    if !is_object(text) {
        return Err(ParseError::InvalidEnvelope);
    }
    let inbound: Inbound = serde_json::from_str(text).map_err(|_| ParseError::InvalidEnvelope)?;
    if inbound.v != u64::from(VERSION) {
        return Err(ParseError::UnsupportedVersion);
    }
    Ok(inbound)
}

fn parse_payload<'a, P: Deserialize<'a>>(
    kind: &'static str,
    payload: &'a RawValue,
) -> Result<P, ParseError> {
    if !is_object(payload.get()) {
        return Err(ParseError::InvalidPayload(kind));
    }
    serde_json::from_str(payload.get()).map_err(|_| ParseError::InvalidPayload(kind))
}

/// Defines all messages from one side. `$used` is that side's correlation
/// field and `$unused` is the other side's, which must be absent.
macro_rules! messages {
    ($(#[$meta:meta])* $name:ident, $used:ident, $unused:ident,
     { $($variant:ident($payload:ty) = $kind:literal, $correlation:ident;)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $name { $($variant($payload)),* }

        impl $name {
            /// Every message type name for this side.
            pub const TYPES: &'static [&'static str] = &[$($kind),*];

            pub fn kind(&self) -> &'static str {
                match self { $(Self::$variant(_) => $kind),* }
            }
        }

        impl Envelope<$name> {
            /// Validates one text frame of at most `max_bytes` bytes.
            pub fn parse(text: &str, max_bytes: usize) -> Result<Self, ParseError> {
                let inbound = parse_inbound(text, max_bytes)?;
                let (kind, rule) = match inbound.kind.as_str() {
                    $($kind => ($kind, Correlation::$correlation),)*
                    _ => return Err(ParseError::UnknownType),
                };
                let valid = match rule {
                    Correlation::Required => inbound.$used.is_some(),
                    Correlation::Optional => true,
                    Correlation::None => inbound.$used.is_none(),
                };
                if !valid || inbound.$unused.is_some() {
                    return Err(ParseError::InvalidCorrelation(kind));
                }
                let message = match kind {
                    $($kind => $name::$variant(parse_payload(kind, inbound.payload)?),)*
                    _ => return Err(ParseError::UnknownType),
                };
                Ok(Self { correlation: inbound.$used, message })
            }

            pub fn to_json(&self) -> serde_json::Result<String> {
                match &self.message {
                    $($name::$variant(payload) => serde_json::to_string(&Outbound {
                        v: VERSION,
                        kind: $kind,
                        $used: self.correlation.as_ref(),
                        $unused: None,
                        payload,
                    })),*
                }
            }
        }
    };
}

messages!(
    /// A message from a client.
    ClientMessage, id, re, {
        Hello(Hello) = "hello", Required;
        SessionStart(SessionStart) = "session.start", Required;
        Heartbeat(Empty) = "heartbeat", Required;
        SessionClose(SessionClose) = "session.close", None;
        PairingBegin(PairingBegin) = "pairing.begin", Required;
        PairingNonce(PairingNonce) = "pairing.nonce", Required;
        PairingApprove(Empty) = "pairing.approve", Required;
        PairingRevoke(Empty) = "pairing.revoke", Required;
        PointerMove(PointerMove) = "pointer.move", None;
        PointerButton(PointerButtonEvent) = "pointer.button", Optional;
        PointerScroll(PointerScroll) = "pointer.scroll", None;
        KeyboardText(TypeText) = "keyboard.text", Required;
        KeyboardKey(KeyEvent) = "keyboard.key", Required;
        ClipboardGetHost(Empty) = "clipboard.get_host", Required;
        ClipboardListHost(Empty) = "clipboard.list_host", Required;
        ClipboardSetHost(ClipboardContent) = "clipboard.set_host", Required;
        TransferList(Empty) = "transfer.list", Required;
        TransferOffer(TransferOffer) = "transfer.offer", Required;
        TransferRequest(TransferRequest) = "transfer.request", Required;
        TransferCancel(TransferRef) = "transfer.cancel", Required;
    }
);

messages!(
    /// A message from the host.
    HostMessage, re, id, {
        HelloAck(HelloAck) = "hello.ack", Required;
        SessionReady(SessionReady) = "session.ready", Required;
        Capabilities(Capabilities) = "capabilities", None;
        Heartbeat(Empty) = "heartbeat", Required;
        SessionClose(SessionClose) = "session.close", None;
        Ack(Empty) = "ack", Required;
        PairingCommit(PairingCommit) = "pairing.commit", Required;
        PairingChallenge(PairingChallenge) = "pairing.challenge", Required;
        PairingComplete(PairingComplete) = "pairing.complete", Required;
        ClipboardHostResult(ClipboardContent) = "clipboard.host_result", Required;
        ClipboardHostList(ClipboardList) = "clipboard.host_list", Required;
        ClipboardStatus(ClipboardStatus) = "clipboard.status", Required;
        TransferListResult(TransferListResult) = "transfer.list_result", Required;
        TransferAccept(TransferAccept) = "transfer.accept", Required;
        TransferProgress(TransferBytes) = "transfer.progress", None;
        TransferCancelled(TransferRef) = "transfer.cancelled", Optional;
        TransferComplete(TransferBytes) = "transfer.complete", None;
        Error(ErrorReply) = "error", Optional;
    }
);

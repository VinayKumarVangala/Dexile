//! Protocol version 1. See `docs/architecture/protocol.md`.

mod envelope;
mod messages;
mod types;

pub use envelope::{ClientMessage, Envelope, HostMessage, ParseError};
pub use messages::*;
pub use types::*;

pub const VERSION: u16 = 1;
/// Largest message accepted before authentication, in bytes.
pub const MAX_UNAUTHENTICATED_MESSAGE: usize = 8 * 1024;
/// Largest message accepted after authentication, in bytes.
pub const MAX_MESSAGE: usize = 2 * 1024 * 1024;

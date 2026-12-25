//! Platform-independent logic for the DEXILE host.

mod connection;
mod crypto;
mod held;
mod host;
mod identity;
mod network;
mod pairing;
pub mod protocol;
mod store;
mod transfer;

pub use host::{
    Config, ConnectedClient, Host, HostError, PairingAttempt, PairingView, SharedFileView, Snapshot,
};
pub use store::{DeviceView, Settings};
pub use transfer::TransferView;

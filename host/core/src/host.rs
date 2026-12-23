//! The running host and the operations available to its window.

use std::{
    fs, io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use dexile_platform::{ClipboardAdapter, InputAdapter, Platform, PlatformError};
use serde::Serialize;
use tokio::{sync::Notify, sync::mpsc, task::JoinHandle};
use tokio_util::sync::CancellationToken;

use crate::{
    crypto::{self, RandomError},
    identity::Identity,
    network,
    pairing::Pairing,
    protocol::*,
    store::{DeviceView, Settings, Store},
    transfer::{ReceiveRules, TransferView, Transfers, byte_count, remove_stale_parts},
};

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("a file could not be read or written: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error(transparent)]
    Random(#[from] RandomError),
    #[error("the computer's identity key could not be used")]
    Identity,
    #[error("the settings file is damaged")]
    Settings,
    #[error("that value is not allowed")]
    InvalidSetting,
    #[error("that item no longer exists")]
    NotFound,
}

pub struct Config {
    pub data_folder: PathBuf,
    pub default_receive_folder: PathBuf,
    /// Overrides the saved port. Zero picks a free one.
    pub port: Option<u16>,
    pub loopback_only: bool,
}

pub(crate) struct Active {
    pub session: OpaqueId,
    pub device: OpaqueId,
    pub name: String,
    pub address: IpAddr,
    pub since: u64,
    pub close: mpsc::UnboundedSender<CloseReason>,
}

struct SharedFile {
    id: OpaqueId,
    path: PathBuf,
}

#[derive(Default)]
struct NetworkState {
    addresses: Vec<Ipv4Addr>,
    public_network_skipped: bool,
    listen_failed: bool,
    bound: Option<SocketAddr>,
}

pub(crate) struct Inner {
    pub identity: Identity,
    pub platform: Arc<dyn Platform>,
    pub transfers: Arc<Transfers>,
    pub loopback_only: bool,
    pub network_changed: Notify,
    port: Option<u16>,
    store: Mutex<Store>,
    pairing: Mutex<Pairing>,
    active: Mutex<Option<Active>>,
    shared: Mutex<Vec<SharedFile>>,
    network: Mutex<NetworkState>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Inner {
    pub fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }

    pub fn pairing(&self) -> MutexGuard<'_, Pairing> {
        lock(&self.pairing)
    }

    pub fn port(&self) -> u16 {
        self.port.unwrap_or_else(|| self.store().settings().port)
    }

    pub fn set_bound(&self, address: SocketAddr) {
        lock(&self.network).bound = Some(address);
    }

    pub fn set_network(&self, addresses: Vec<Ipv4Addr>, skipped: bool, failed: bool) {
        let mut network = lock(&self.network);
        network.addresses = addresses;
        network.public_network_skipped = skipped;
        network.listen_failed = failed;
    }

    /// One device controls the computer at a time. The same device may replace
    /// its own session, which it needs after losing its connection.
    pub fn begin_session(&self, new: Active) -> Result<(), ErrorCode> {
        // Locking the store first makes revocation and sign-in exclusive.
        let store = self.store();
        let mut active = lock(&self.active);
        if store.device(&new.device).is_none() {
            return Err(ErrorCode::AuthenticationFailed);
        }
        if let Some(current) = &*active {
            if current.device != new.device {
                return Err(ErrorCode::SessionBusy);
            }
            let _ = current.close.send(CloseReason::Replaced);
        }
        *active = Some(new);
        Ok(())
    }

    pub fn end_session(&self, session: &OpaqueId) {
        lock(&self.active).take_if(|active| active.session == *session);
    }

    fn close_session(&self, reason: CloseReason, device: Option<&OpaqueId>) {
        if let Some(active) = &*lock(&self.active)
            && device.is_none_or(|device| active.device == *device)
        {
            // Fails only if the session has just ended by itself.
            let _ = active.close.send(reason);
        }
    }

    pub fn receive_rules(&self) -> ReceiveRules {
        let store = self.store();
        let settings = store.settings();
        ReceiveRules {
            folder: settings.receive_folder.clone(),
            max_bytes: settings.max_file_bytes,
        }
    }

    pub fn offered_files(&self) -> Vec<OfferedFile> {
        lock(&self.shared)
            .iter()
            .filter_map(|file| {
                let data = fs::metadata(&file.path)
                    .ok()
                    .filter(fs::Metadata::is_file)?;
                Some(OfferedFile {
                    file_id: file.id,
                    name: FileName::try_from(file_name(&file.path)).ok()?,
                    size: byte_count(data.len()).ok()?,
                })
            })
            .collect()
    }

    pub fn shared_path(&self, id: &OpaqueId) -> Option<PathBuf> {
        lock(&self.shared)
            .iter()
            .find(|file| file.id == *id)
            .map(|file| file.path.clone())
    }

    pub fn capabilities(&self) -> Option<Capabilities> {
        let input = InputAdapter::capabilities(&*self.platform);
        let clipboard = ClipboardAdapter::capabilities(&*self.platform);
        let max_file_bytes = self.store().settings().max_file_bytes;
        let mut name: String = self.platform.host_name();
        name.retain(|c| !c.is_ascii_control());
        let name: String = name.chars().take(64).collect();
        Some(Capabilities {
            protocol_version: ProtocolVersion::new(i64::from(VERSION))?,
            host: HostInfo {
                name: DisplayName::try_from(name)
                    .or_else(|_| "Computer".to_owned().try_into())
                    .ok()?,
                os: serde_json::from_value(self.platform.os().into()).ok()?,
                version: VersionString::try_from(env!("CARGO_PKG_VERSION").to_owned()).ok()?,
            },
            flags: CapabilityFlags {
                pointer_move: input.pointer_move,
                pointer_buttons: input.pointer_buttons,
                scroll: input.scroll,
                text: input.text,
                special_keys: input.special_keys,
                clipboard_read_text: clipboard.read_text,
                clipboard_write_text: clipboard.write_text,
                files_upload: true,
                files_download: true,
                files_cancel: true,
                presentation_controls: input.special_keys,
                media_controls: input.media_keys,
            },
            limits: Limits {
                max_text_chars: Bounded::new(4096)?,
                max_clipboard_bytes: Bounded::new(262_144)?,
                max_file_bytes: byte_count(max_file_bytes).ok()?,
            },
        })
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Everything that the host window shows.
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub host_name: String,
    pub fingerprint: String,
    pub port: u16,
    pub addresses: Vec<Ipv4Addr>,
    pub public_network_skipped: bool,
    pub listen_failed: bool,
    pub connected: Option<ConnectedClient>,
    pub pairing: Option<PairingView>,
    pub devices: Vec<DeviceView>,
    pub shared: Vec<SharedFileView>,
    pub transfers: Vec<TransferView>,
    pub settings: Settings,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectedClient {
    pub device: OpaqueId,
    pub name: String,
    pub address: IpAddr,
    pub since: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairingView {
    /// Contains a secret. Show it as a QR code and never log it.
    pub qr_text: String,
    pub seconds_left: u64,
    pub attempt: Option<PairingAttempt>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairingAttempt {
    pub device_name: String,
    pub code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SharedFileView {
    pub id: OpaqueId,
    pub name: String,
}

/// A running host. Dropping it stops the network and releases held input.
pub struct Host {
    inner: Arc<Inner>,
    stop: CancellationToken,
    network: Option<JoinHandle<()>>,
}

impl Host {
    /// Starts the host. Call this inside a Tokio runtime.
    pub fn start(config: Config, platform: Arc<dyn Platform>) -> Result<Self, HostError> {
        fs::create_dir_all(&config.data_folder)?;
        let store = Store::load(&config.data_folder, &config.default_receive_folder)?;
        remove_stale_parts(&store.settings().receive_folder);
        let inner = Arc::new(Inner {
            identity: Identity::load_or_create(&config.data_folder, &*platform)?,
            transfers: Transfers::new(platform.clone()),
            platform,
            loopback_only: config.loopback_only,
            network_changed: Notify::new(),
            port: config.port,
            store: Mutex::new(store),
            pairing: Mutex::default(),
            active: Mutex::default(),
            shared: Mutex::default(),
            network: Mutex::default(),
        });
        let stop = CancellationToken::new();
        let network = Some(tokio::spawn(network::run(inner.clone(), stop.clone())));
        Ok(Self {
            inner,
            stop,
            network,
        })
    }

    /// Ends the session properly before the program exits.
    pub async fn shut_down(mut self) {
        self.inner.close_session(CloseReason::Shutdown, None);
        for _ in 0..20 {
            if lock(&self.inner.active).is_none() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        self.stop.cancel();
        if let Some(network) = self.network.take() {
            let _ = network.await;
        }
    }

    /// An address where the host is listening, once it is ready.
    pub fn bound_address(&self) -> Option<SocketAddr> {
        lock(&self.inner.network).bound
    }

    pub fn fingerprint(&self) -> [u8; 32] {
        self.inner.identity.fingerprint
    }

    pub fn snapshot(&self) -> Snapshot {
        let inner = &self.inner;
        let (addresses, public_network_skipped, listen_failed) = {
            let network = lock(&inner.network);
            (
                network.addresses.clone(),
                network.public_network_skipped,
                network.listen_failed,
            )
        };
        let port = inner.port();
        let pairing = self.pairing_view(&addresses, port);
        let connected = lock(&inner.active).as_ref().map(|active| ConnectedClient {
            device: active.device,
            name: active.name.clone(),
            address: active.address,
            since: active.since,
        });
        let shared = lock(&inner.shared)
            .iter()
            .map(|file| SharedFileView {
                id: file.id,
                name: file_name(&file.path),
            })
            .collect();
        let store = inner.store();
        Snapshot {
            host_name: inner.platform.host_name(),
            fingerprint: crypto::encode(&inner.identity.fingerprint),
            port,
            addresses,
            public_network_skipped,
            listen_failed,
            connected,
            pairing,
            devices: store
                .devices()
                .iter()
                .map(|device| DeviceView {
                    id: device.id,
                    name: device.name.as_str().to_owned(),
                    paired_at: device.paired_at,
                    joined_openly: device.joined_openly,
                })
                .collect(),
            shared,
            transfers: inner.transfers.views(),
            settings: store.settings().clone(),
        }
    }

    fn pairing_view(&self, addresses: &[Ipv4Addr], port: u16) -> Option<PairingView> {
        let mut pairing = self.inner.pairing();
        let (token, left) = pairing.current_token().ok()??;
        let mut qr_text = format!(
            "dexile://pair?v={VERSION}&p={port}&f={}&t={}",
            crypto::encode(&self.inner.identity.fingerprint),
            crypto::encode(&token)
        );
        for address in addresses.iter().take(4) {
            qr_text.push_str(&format!("&h={address}"));
        }
        let attempt = pairing
            .waiting()
            .map(|(device_name, code)| PairingAttempt { device_name, code });
        Some(PairingView {
            qr_text,
            seconds_left: left.as_secs(),
            attempt,
        })
    }

    pub fn open_pairing(&self) -> Result<(), HostError> {
        let mut pairing = self.inner.pairing();
        if !pairing.is_open() {
            pairing.open()?;
        }
        Ok(())
    }

    pub fn close_pairing(&self) {
        self.inner.pairing().close();
    }

    pub fn decide_pairing(&self, approved: bool) {
        self.inner.pairing().decide(approved);
    }

    pub fn disconnect(&self) {
        self.inner.close_session(CloseReason::User, None);
    }

    /// Removes a device and ends its session at once.
    pub fn revoke(&self, device: &OpaqueId) -> Result<(), HostError> {
        let mut store = self.inner.store();
        let result = store.remove_device(device);
        self.inner.close_session(CloseReason::Revoked, Some(device));
        result
    }

    /// Offers files that the user picked. Nothing else is ever listed.
    pub fn share_files(&self, paths: Vec<PathBuf>) -> Result<(), HostError> {
        let mut shared = lock(&self.inner.shared);
        for path in paths {
            if path.is_file() && !shared.iter().any(|file| file.path == path) {
                shared.push(SharedFile {
                    id: Bytes(crypto::random()?),
                    path,
                });
            }
        }
        Ok(())
    }

    pub fn stop_sharing(&self, id: &OpaqueId) {
        lock(&self.inner.shared).retain(|file| file.id != *id);
    }

    pub fn cancel_transfer(&self, id: &OpaqueId) -> Result<(), HostError> {
        self.inner
            .transfers
            .cancel(id, None)
            .map_err(|_| HostError::NotFound)
    }

    pub fn change_settings(&self, settings: Settings) -> Result<(), HostError> {
        let valid = settings.port >= 1024
            && settings.receive_folder.is_absolute()
            && (1..=1 << 40).contains(&settings.max_file_bytes);
        if !valid {
            return Err(HostError::InvalidSetting);
        }
        // The default folder does not exist before the first transfer.
        fs::create_dir_all(&settings.receive_folder)?;
        self.inner.store().set_settings(settings)?;
        self.inner.network_changed.notify_one();
        Ok(())
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.inner.close_session(CloseReason::Shutdown, None);
        self.stop.cancel();
    }
}

//! Settings and paired devices, kept in one JSON file.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{
    HostError,
    protocol::{DisplayName, OpaqueId, PublicKey},
};

pub const DEFAULT_PORT: u16 = 47823;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub port: u16,
    pub receive_folder: PathBuf,
    pub max_file_bytes: u64,
    /// Listen on networks that the operating system marks as public.
    pub allow_public_networks: bool,
    /// Ask for a click on the host even when a phone scanned the QR code.
    pub approve_qr_pairing: bool,
    /// Let any phone on the network pair without approval.
    pub open_to_connect: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            receive_folder: PathBuf::new(),
            max_file_bytes: 2 << 30,
            allow_public_networks: false,
            approve_qr_pairing: false,
            open_to_connect: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: OpaqueId,
    pub name: DisplayName,
    pub public_key: PublicKey,
    pub paired_at: u64,
    /// Nobody approved this device.
    #[serde(default)]
    pub joined_openly: bool,
}

/// A paired device as shown to the user.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceView {
    pub id: OpaqueId,
    pub name: String,
    pub paired_at: u64,
    pub joined_openly: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Data {
    settings: Settings,
    devices: Vec<Device>,
}

pub struct Store {
    path: PathBuf,
    data: Data,
}

impl Store {
    pub fn load(folder: &Path, receive_folder: &Path) -> Result<Self, HostError> {
        let path = folder.join("host.json");
        let mut data: Data = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| HostError::Settings)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Data::default(),
            Err(error) => return Err(error.into()),
        };
        if data.settings.receive_folder.as_os_str().is_empty() {
            data.settings.receive_folder = receive_folder.to_owned();
        }
        Ok(Self { path, data })
    }

    pub fn settings(&self) -> &Settings {
        &self.data.settings
    }

    pub fn devices(&self) -> &[Device] {
        &self.data.devices
    }

    pub fn device(&self, id: &OpaqueId) -> Option<&Device> {
        self.data.devices.iter().find(|device| device.id == *id)
    }

    pub fn set_settings(&mut self, settings: Settings) -> Result<(), HostError> {
        let old = std::mem::replace(&mut self.data.settings, settings);
        self.save().inspect_err(|_| self.data.settings = old)
    }

    /// Adds a device. Pairing the same phone again replaces its old entry.
    pub fn add_device(&mut self, device: Device) -> Result<(), HostError> {
        let old = self.data.devices.clone();
        self.data
            .devices
            .retain(|known| known.public_key != device.public_key);
        self.data.devices.push(device);
        self.save().inspect_err(|_| self.data.devices = old)
    }

    pub fn remove_device(&mut self, id: &OpaqueId) -> Result<(), HostError> {
        // Removal stays in effect for this run even if saving fails.
        self.data.devices.retain(|device| device.id != *id);
        self.save()
    }

    fn save(&self) -> Result<(), HostError> {
        let json = serde_json::to_vec_pretty(&self.data).map_err(|_| HostError::Settings)?;
        Ok(write_atomically(&self.path, &json)?)
    }
}

pub fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    let mut file = fs::File::create(&temporary)?;
    io::Write::write_all(&mut file, bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, path)
}

pub fn unix_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

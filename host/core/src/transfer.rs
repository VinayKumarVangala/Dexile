//! File transfers: tickets, streaming, safe naming and clean-up.

use std::{
    collections::HashMap,
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    body::Body,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use dexile_platform::Platform;
use futures_util::{StreamExt, stream};
use serde::Serialize;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncWriteExt},
    sync::mpsc,
};
use tokio_util::sync::CancellationToken;

use crate::{
    crypto,
    protocol::{
        ByteCount, Bytes, Bytes32, ConflictPolicy, ErrorCode, FileName, HostMessage, OpaqueId,
        TransferAccept, TransferBytes, TransferRef,
    },
};

const TICKET_LIFETIME: Duration = Duration::from_secs(30);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(200);
/// A stalled connection must not keep a transfer open for ever.
const STALL_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ACTIVE: usize = 4;
const PART_PREFIX: &str = ".dexile-";
const PART_SUFFIX: &str = ".part";

#[derive(Clone)]
enum Kind {
    Upload {
        folder: PathBuf,
        name: String,
        conflict: ConflictPolicy,
    },
    Download {
        path: PathBuf,
    },
}

/// The session that owns a transfer, and how to reach its client.
#[derive(Clone)]
pub struct Owner {
    pub session: OpaqueId,
    pub events: mpsc::UnboundedSender<HostMessage>,
}

struct Transfer {
    owner: Owner,
    ticket: [u8; 32],
    created: Instant,
    started: bool,
    name: String,
    size: u64,
    done: u64,
    kind: Kind,
    cancel: CancellationToken,
}

#[derive(Debug, Clone, Serialize)]
pub struct TransferView {
    pub id: OpaqueId,
    pub name: String,
    pub incoming: bool,
    pub size: u64,
    pub done: u64,
}

pub struct Transfers {
    platform: Arc<dyn Platform>,
    active: Mutex<HashMap<OpaqueId, Transfer>>,
}

/// What an upload must respect, taken from the host settings.
pub struct ReceiveRules {
    pub folder: PathBuf,
    pub max_bytes: u64,
}

impl Transfers {
    pub fn new(platform: Arc<dyn Platform>) -> Arc<Self> {
        Arc::new(Self {
            platform,
            active: Mutex::default(),
        })
    }

    fn active(&self) -> MutexGuard<'_, HashMap<OpaqueId, Transfer>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn views(&self) -> Vec<TransferView> {
        let active = self.active();
        let mut views: Vec<_> = active
            .iter()
            .map(|(id, transfer)| TransferView {
                id: *id,
                name: transfer.name.clone(),
                incoming: matches!(transfer.kind, Kind::Upload { .. }),
                size: transfer.size,
                done: transfer.done,
            })
            .collect();
        views.sort_by(|a, b| a.name.cmp(&b.name));
        views
    }

    pub fn offer_upload(
        &self,
        owner: Owner,
        name: &FileName,
        size: ByteCount,
        conflict: ConflictPolicy,
        rules: &ReceiveRules,
    ) -> Result<TransferAccept, ErrorCode> {
        let size = size.get() as u64;
        let name = name.as_str();
        if !self.platform.is_valid_file_name(name) || name.starts_with(PART_PREFIX) {
            return Err(ErrorCode::InvalidFileName);
        }
        if size > rules.max_bytes {
            return Err(ErrorCode::FileTooLarge);
        }
        fs::create_dir_all(&rules.folder).map_err(|_| ErrorCode::InternalError)?;
        if self
            .platform
            .free_space(&rules.folder)
            .is_some_and(|free| free < size)
        {
            return Err(ErrorCode::InsufficientSpace);
        }
        let exists = |name: &str| fs::symlink_metadata(rules.folder.join(name)).is_ok();
        let name = match conflict {
            ConflictPolicy::Fail if exists(name) => return Err(ErrorCode::FileConflict),
            ConflictPolicy::Rename => alternatives(name)
                .find(|candidate| !exists(candidate))
                .ok_or(ErrorCode::FileConflict)?,
            _ => name.to_owned(),
        };
        let kind = Kind::Upload {
            folder: rules.folder.clone(),
            name: name.clone(),
            conflict,
        };
        self.add(owner, name, size, kind)
    }

    pub fn offer_download(&self, owner: Owner, path: &Path) -> Result<TransferAccept, ErrorCode> {
        let data = fs::metadata(path).map_err(|_| ErrorCode::FileNotFound)?;
        let name = path
            .file_name()
            .ok_or(ErrorCode::FileNotFound)?
            .to_string_lossy();
        if !data.is_file() {
            return Err(ErrorCode::FileNotFound);
        }
        let kind = Kind::Download {
            path: path.to_owned(),
        };
        self.add(owner, name.into_owned(), data.len(), kind)
    }

    fn add(
        &self,
        owner: Owner,
        name: String,
        size: u64,
        kind: Kind,
    ) -> Result<TransferAccept, ErrorCode> {
        let mut active = self.active();
        active.retain(|_, t| t.started || t.created.elapsed() < TICKET_LIFETIME);
        if active.len() >= MAX_ACTIVE {
            return Err(ErrorCode::RateLimited);
        }
        let id = Bytes(crypto::random().map_err(|_| ErrorCode::InternalError)?);
        let ticket = crypto::random().map_err(|_| ErrorCode::InternalError)?;
        let accept = TransferAccept {
            transfer_id: id,
            ticket: Bytes(ticket),
            name: FileName::try_from(name.clone()).map_err(|_| ErrorCode::InvalidFileName)?,
            size: byte_count(size)?,
        };
        let transfer = Transfer {
            owner,
            ticket,
            created: Instant::now(),
            started: false,
            name,
            size,
            done: 0,
            kind,
            cancel: CancellationToken::new(),
        };
        active.insert(id, transfer);
        Ok(accept)
    }

    /// Cancels one transfer. `session` limits this to the caller's own.
    pub fn cancel(&self, id: &OpaqueId, session: Option<&OpaqueId>) -> Result<(), ErrorCode> {
        let mut active = self.active();
        let found = active
            .get(id)
            .filter(|t| session.is_none_or(|s| t.owner.session == *s));
        if found.is_none() {
            return Err(ErrorCode::TransferNotFound);
        }
        if let Some(transfer) = active.remove(id) {
            transfer.cancel.cancel();
            if session.is_none() {
                // Fails only when the client has already gone.
                let _ = transfer
                    .owner
                    .events
                    .send(HostMessage::TransferCancelled(TransferRef {
                        transfer_id: *id,
                    }));
            }
        }
        Ok(())
    }

    pub fn end_session(&self, session: &OpaqueId) {
        self.active().retain(|_, transfer| {
            let keep = transfer.owner.session != *session;
            if !keep {
                transfer.cancel.cancel();
            }
            keep
        });
    }

    /// Uses up the ticket from the request and starts the transfer.
    fn start(
        self: &Arc<Self>,
        id: OpaqueId,
        headers: &HeaderMap,
        upload: bool,
    ) -> Result<Running, ErrorCode> {
        let ticket: Bytes32 = headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Dexile-Ticket "))
            .and_then(|value| serde_json::from_value(value.into()).ok())
            .ok_or(ErrorCode::NotAuthenticated)?;
        let mut active = self.active();
        let transfer = active
            .get_mut(&id)
            .filter(|t| {
                !t.started
                    && t.created.elapsed() < TICKET_LIFETIME
                    && matches!(t.kind, Kind::Upload { .. }) == upload
                    && crypto::secrets_equal(&t.ticket, &ticket.0)
            })
            .ok_or(ErrorCode::NotAuthenticated)?;
        transfer.started = true;
        Ok(Running {
            id,
            transfers: self.clone(),
            owner: transfer.owner.clone(),
            kind: transfer.kind.clone(),
            size: transfer.size,
            done: 0,
            reported: Instant::now(),
            cancel: transfer.cancel.clone(),
            finished: false,
        })
    }

    pub async fn receive(
        self: Arc<Self>,
        id: OpaqueId,
        headers: HeaderMap,
        body: Body,
    ) -> Response {
        let mut running = match self.start(id, &headers, true) {
            Ok(running) => running,
            Err(code) => return error_response(code),
        };
        let length = headers
            .get(header::CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok());
        if length != Some(running.size) {
            running.fail(ErrorCode::InvalidMessage);
            return error_response(ErrorCode::InvalidMessage);
        }
        match running.write(body).await {
            Ok(()) => {
                running.succeed();
                StatusCode::NO_CONTENT.into_response()
            }
            Err(code) => {
                running.fail(code);
                error_response(code)
            }
        }
    }

    pub async fn send(self: Arc<Self>, id: OpaqueId, headers: HeaderMap) -> Response {
        let mut running = match self.start(id, &headers, false) {
            Ok(running) => running,
            Err(code) => return error_response(code),
        };
        let Kind::Download { path } = running.kind.clone() else {
            return error_response(ErrorCode::InternalError);
        };
        let file = match File::open(&path).await {
            Ok(file) => file,
            Err(_) => {
                running.fail(ErrorCode::FileNotFound);
                return error_response(ErrorCode::FileNotFound);
            }
        };
        let size = running.size;
        let chunks = stream::unfold(Some((running, file)), |state| async move {
            let (mut running, mut file) = state?;
            if running.done == running.size {
                running.succeed();
                return None;
            }
            let wanted = (running.size - running.done).min(64 * 1024) as usize;
            let mut buffer = vec![0; wanted];
            let read = tokio::select! {
                () = running.cancel.cancelled() => Err(io::Error::other("cancelled")),
                result = file.read(&mut buffer) => result,
            };
            match read {
                Ok(count) if count > 0 => {
                    buffer.truncate(count);
                    running.advance(count);
                    Some((Ok(buffer), Some((running, file))))
                }
                // The file shrank, could not be read, or was cancelled.
                _ => {
                    running.fail(ErrorCode::TransferInterrupted);
                    Some((Err(io::Error::from(ErrorKind::UnexpectedEof)), None))
                }
            }
        });
        let headers = [
            (header::CONTENT_LENGTH, size.to_string()),
            (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        ];
        (headers, Body::from_stream(chunks)).into_response()
    }
}

/// A transfer in progress. Dropping it early counts as an interruption.
struct Running {
    id: OpaqueId,
    transfers: Arc<Transfers>,
    owner: Owner,
    kind: Kind,
    size: u64,
    done: u64,
    reported: Instant,
    cancel: CancellationToken,
    finished: bool,
}

impl Running {
    async fn write(&mut self, body: Body) -> Result<(), ErrorCode> {
        let Kind::Upload {
            folder,
            name,
            conflict,
        } = self.kind.clone()
        else {
            return Err(ErrorCode::InternalError);
        };
        let part = PartFile(folder.join(format!(
            "{PART_PREFIX}{}{PART_SUFFIX}",
            crypto::encode(&self.id.0)
        )));
        let mut file = File::create_new(&part.0)
            .await
            .map_err(|e| storage_error(&e))?;
        let mut chunks = body.into_data_stream();
        loop {
            let chunk = tokio::select! {
                () = self.cancel.cancelled() => return Err(ErrorCode::TransferInterrupted),
                next = tokio::time::timeout(STALL_TIMEOUT, chunks.next()) => {
                    next.map_err(|_| ErrorCode::TransferInterrupted)?
                }
            };
            let Some(chunk) = chunk else { break };
            let chunk = chunk.map_err(|_| ErrorCode::TransferInterrupted)?;
            if self.done + chunk.len() as u64 > self.size {
                return Err(ErrorCode::FileTooLarge);
            }
            file.write_all(&chunk)
                .await
                .map_err(|e| storage_error(&e))?;
            self.advance(chunk.len());
        }
        if self.done != self.size {
            return Err(ErrorCode::TransferInterrupted);
        }
        file.sync_all().await.map_err(|e| storage_error(&e))?;
        drop(file);
        if self.cancel.is_cancelled() {
            return Err(ErrorCode::TransferInterrupted);
        }
        let target = publish(&part.0, &folder, &name, conflict)?;
        if self.transfers.platform.mark_received(&target).is_err() {
            tracing::warn!("a received file could not be marked as coming from another device");
        }
        Ok(())
    }

    fn advance(&mut self, count: usize) {
        self.done += count as u64;
        if let Some(transfer) = self.transfers.active().get_mut(&self.id) {
            transfer.done = self.done;
        }
        if self.reported.elapsed() >= PROGRESS_INTERVAL {
            self.reported = Instant::now();
            self.report(HostMessage::TransferProgress);
        }
    }

    fn report(&self, message: fn(TransferBytes) -> HostMessage) {
        if let Ok(bytes) = byte_count(self.done) {
            // Fails only when the client has already gone.
            let _ = self.owner.events.send(message(TransferBytes {
                transfer_id: self.id,
                bytes,
            }));
        }
    }

    fn succeed(&mut self) {
        self.finished = true;
        self.transfers.active().remove(&self.id);
        self.report(HostMessage::TransferComplete);
    }

    fn fail(&mut self, code: ErrorCode) {
        self.finished = true;
        // A cancelled transfer has already been removed and reported.
        if self.transfers.active().remove(&self.id).is_some() {
            let error = crate::connection::error(code, Some(self.id));
            let _ = self.owner.events.send(error);
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if !self.finished {
            if self.done == self.size && matches!(self.kind, Kind::Download { .. }) {
                self.succeed();
            } else {
                self.fail(ErrorCode::TransferInterrupted);
            }
        }
    }
}

/// An incomplete file, deleted unless it was moved to its final name.
struct PartFile(PathBuf);

impl Drop for PartFile {
    fn drop(&mut self) {
        match fs::remove_file(&self.0) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                tracing::warn!("an incomplete file could not be deleted");
            }
            _ => {}
        }
    }
}

/// Moves a finished file into place without ever replacing one by accident.
fn publish(
    part: &Path,
    folder: &Path,
    name: &str,
    conflict: ConflictPolicy,
) -> Result<PathBuf, ErrorCode> {
    let move_to = |target: PathBuf| match fs::rename(part, &target) {
        Ok(()) => Ok(target),
        Err(error) => Err(storage_error(&error)),
    };
    if conflict == ConflictPolicy::Replace {
        return move_to(folder.join(name));
    }
    let limit = if conflict == ConflictPolicy::Rename {
        usize::MAX
    } else {
        1
    };
    for candidate in alternatives(name).take(limit) {
        let target = folder.join(candidate);
        // Creating the name first makes the claim atomic.
        match fs::File::create_new(&target) {
            Ok(_) => {
                return move_to(target.clone()).inspect_err(|_| {
                    let _ = fs::remove_file(&target);
                });
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(storage_error(&error)),
        }
    }
    Err(ErrorCode::FileConflict)
}

/// `a.txt`, `a (1).txt`, `a (2).txt` and so on.
fn alternatives(name: &str) -> impl Iterator<Item = String> + '_ {
    let (stem, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    (0..1000).map(move |n| {
        if n == 0 {
            name.to_owned()
        } else {
            format!("{stem} ({n}){extension}")
        }
    })
}

/// Deletes parts left by a crash.
pub fn remove_stale_parts(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(PART_PREFIX) && name.ends_with(PART_SUFFIX) {
            drop(PartFile(entry.path()));
        }
    }
}

pub fn byte_count(value: u64) -> Result<ByteCount, ErrorCode> {
    i64::try_from(value)
        .ok()
        .and_then(ByteCount::new)
        .ok_or(ErrorCode::FileTooLarge)
}

fn storage_error(error: &io::Error) -> ErrorCode {
    match error.kind() {
        ErrorKind::StorageFull => ErrorCode::InsufficientSpace,
        ErrorKind::InvalidFilename => ErrorCode::InvalidFileName,
        _ => ErrorCode::InternalError,
    }
}

fn error_response(code: ErrorCode) -> Response {
    let status = match code {
        ErrorCode::NotAuthenticated => StatusCode::UNAUTHORIZED,
        ErrorCode::FileNotFound => StatusCode::NOT_FOUND,
        ErrorCode::FileConflict => StatusCode::CONFLICT,
        ErrorCode::InternalError => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::BAD_REQUEST,
    };
    (status, axum::Json(serde_json::json!({ "code": code }))).into_response()
}

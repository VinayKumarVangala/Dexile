//! One WebSocket connection, from `hello` to release of held input.

use std::{collections::HashSet, net::SocketAddr, sync::Arc, time::Duration};

use axum::extract::ws::{Message, WebSocket};
use dexile_platform::PlatformError;
use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, sleep_until, timeout},
};

use crate::{
    crypto::{self, Binding},
    held::HeldInput,
    host::{Active, Inner},
    pairing,
    protocol::*,
    store::{Device, unix_time},
    transfer::Owner,
};

const START_TIMEOUT: Duration = Duration::from_secs(10);
const SEND_TIMEOUT: Duration = Duration::from_secs(5);
const HEARTBEAT: Duration = Duration::from_secs(2);
const SESSION_TIMEOUT: Duration = Duration::from_secs(6);
const MAX_INPUT_PER_SECOND: u32 = 250;
const MAX_VIOLATIONS: u32 = 5;
/// Limits what open pairing can add.
const MAX_DEVICES: usize = 50;

/// Why a connection ended.
enum End {
    /// The client left or cannot be reached, so nothing can be sent.
    Gone,
    /// The host tells the client why it is closing.
    Refused(ErrorCode, Option<RequestId>),
    Closed(CloseReason),
}

type Request = Envelope<ClientMessage>;

pub fn error(code: ErrorCode, transfer_id: Option<OpaqueId>) -> HostMessage {
    use ErrorCode::*;
    let (text, retryable) = match code {
        UnsupportedVersion => (
            "This version of DEXILE is not compatible. Update both.",
            false,
        ),
        InvalidMessage => ("The request was not valid.", false),
        MessageTooLarge => ("The request was too large.", false),
        RateLimited => ("Too many requests at once. Try again shortly.", true),
        NotAuthenticated => ("Connect to the computer first.", false),
        PermissionDenied => ("This device is not allowed to do that.", false),
        SessionExpired => ("The session has ended. Connect again.", true),
        SessionBusy => ("Another device is controlling this computer.", true),
        AuthenticationFailed => (
            "The computer does not recognise this device. Pair again.",
            false,
        ),
        PairingNotActive => ("Open the pairing screen on the computer first.", true),
        PairingBusy => ("Another device is pairing. Try again shortly.", true),
        PairingExpired => ("The pairing code expired. Use the new one.", true),
        PairingRejected => ("Pairing was not approved.", true),
        UnsupportedCapability => ("This computer does not support that.", false),
        InputRestricted => ("The active window does not accept remote input.", false),
        InputFailed => ("The computer did not accept the input.", true),
        ClipboardEmpty => ("The computer clipboard is empty.", true),
        ClipboardUnsupportedFormat => ("The computer clipboard does not contain text.", false),
        ClipboardTooLarge => ("The clipboard text is too large to send.", false),
        ClipboardUnavailable => ("Another program is using the clipboard. Try again.", true),
        FileNotFound => ("The file is no longer available.", false),
        FileConflict => ("A file with this name already exists.", true),
        FileTooLarge => ("The file is larger than the computer allows.", false),
        InvalidFileName => ("The computer cannot use this file name.", false),
        InsufficientSpace => ("The computer does not have enough free space.", false),
        TransferNotFound => ("The transfer has already ended.", false),
        TransferInterrupted => ("The transfer was interrupted.", true),
        InternalError => ("Something went wrong on the computer.", true),
    };
    let message = ErrorText::try_from(text.to_owned()).expect("error texts are short");
    HostMessage::Error(ErrorReply {
        code,
        message,
        retryable,
        transfer_id,
    })
}

struct Wire(WebSocket);

impl Wire {
    async fn send(&mut self, message: HostMessage, re: Option<RequestId>) -> Result<(), End> {
        let json = Envelope {
            correlation: re,
            message,
        }
        .to_json()
        .map_err(|_| End::Gone)?;
        match timeout(SEND_TIMEOUT, self.0.send(Message::Text(json.into()))).await {
            Ok(Ok(())) => Ok(()),
            _ => Err(End::Gone),
        }
    }

    /// The next message. `Err(End::Refused)` means that it was not valid.
    async fn receive(&mut self, max_bytes: usize) -> Result<Request, End> {
        loop {
            match self.0.recv().await {
                Some(Ok(Message::Text(text))) => {
                    return Envelope::<ClientMessage>::parse(&text, max_bytes)
                        .map_err(|error| End::Refused(error.into(), None));
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Binary(_))) => {
                    return Err(End::Refused(ErrorCode::InvalidMessage, None));
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return Err(End::Gone),
            }
        }
    }

    async fn receive_early(&mut self, limit: Duration) -> Result<Request, End> {
        timeout(limit, self.receive(MAX_UNAUTHENTICATED_MESSAGE))
            .await
            .map_err(|_| End::Gone)?
    }
}

pub async fn run(host: Arc<Inner>, socket: WebSocket, peer: SocketAddr) {
    let mut wire = Wire(socket);
    let end = match drive(&host, &mut wire, peer).await {
        Ok(()) | Err(End::Gone) => Ok(()),
        Err(End::Refused(code, re)) => wire.send(error(code, None), re).await,
        Err(End::Closed(reason)) => {
            wire.send(HostMessage::SessionClose(SessionClose { reason }), None)
                .await
        }
    };
    if end.is_ok() {
        // The client may have closed first; either way the connection is over.
        let _ = timeout(SEND_TIMEOUT, wire.0.send(Message::Close(None))).await;
    }
}

async fn drive(host: &Arc<Inner>, wire: &mut Wire, peer: SocketAddr) -> Result<(), End> {
    let internal = |_| End::Refused(ErrorCode::InternalError, None);
    let first = wire.receive_early(START_TIMEOUT).await?;
    let ClientMessage::Hello(hello) = first.message else {
        return Err(End::Refused(ErrorCode::NotAuthenticated, first.correlation));
    };
    if !hello.supported_versions.contains(&VERSION) {
        return Err(End::Refused(
            ErrorCode::UnsupportedVersion,
            first.correlation,
        ));
    }
    let challenge = crypto::random().map_err(internal)?;
    let fingerprint = host.identity.fingerprint;
    let ack = HelloAck {
        version: ProtocolVersion::new(i64::from(VERSION)).ok_or(End::Gone)?,
        host_fingerprint: Bytes(fingerprint),
        challenge: Bytes(challenge),
    };
    wire.send(HostMessage::HelloAck(ack), first.correlation)
        .await?;

    let binding = Binding {
        host: &fingerprint,
        challenge: &challenge,
    };
    let second = wire.receive_early(START_TIMEOUT).await?;
    match second.message {
        ClientMessage::SessionStart(start) => {
            let device = host
                .store()
                .device(&start.device_id)
                .cloned()
                .filter(|device| {
                    let key = device.public_key.as_bytes();
                    binding.session_signature_ok(key, &start.device_id.0, &start.signature.0)
                });
            let Some(device) = device else {
                return Err(End::Refused(
                    ErrorCode::AuthenticationFailed,
                    second.correlation,
                ));
            };
            session(host, wire, device, peer, second.correlation).await
        }
        ClientMessage::PairingBegin(begin) => {
            let re = second.correlation;
            if begin.method == PairingMethod::Open {
                return pair_open(host, wire, &binding, begin, re).await;
            }
            host.pairing()
                .begin(begin.device_name.as_str())
                .map_err(|code| End::Refused(code, re.clone()))?;
            let mut attempt = AttemptGuard {
                host,
                succeeded: false,
            };
            pair(host, wire, &binding, begin, re).await?;
            attempt.succeeded = true;
            Ok(())
        }
        ClientMessage::SessionClose(_) => Ok(()),
        _ => Err(End::Refused(
            ErrorCode::NotAuthenticated,
            second.correlation,
        )),
    }
}

/// Ends the pairing attempt however the exchange stops.
struct AttemptGuard<'a> {
    host: &'a Inner,
    succeeded: bool,
}

impl Drop for AttemptGuard<'_> {
    fn drop(&mut self) {
        self.host.pairing().finish(self.succeeded);
    }
}

/// Pairs without approval, which the user allowed for the whole network.
async fn pair_open(
    host: &Inner,
    wire: &mut Wire,
    binding: &Binding<'_>,
    begin: PairingBegin,
    re: Option<RequestId>,
) -> Result<(), End> {
    let key = begin.device_public_key.as_bytes();
    if !binding.pairing_signature_ok(key, &begin.signature.0) {
        return Err(End::Refused(ErrorCode::AuthenticationFailed, re));
    }
    let refusal = {
        let store = host.store();
        let known = |device: &Device| device.public_key == begin.device_public_key;
        if !store.settings().open_to_connect {
            Some(ErrorCode::PairingNotActive)
        } else if store.devices().len() >= MAX_DEVICES && !store.devices().iter().any(known) {
            Some(ErrorCode::PermissionDenied)
        } else {
            None
        }
    };
    match refusal {
        Some(code) => Err(End::Refused(code, re)),
        None => complete(host, wire, begin, re).await,
    }
}

/// Stores the device and tells it its ID.
async fn complete(
    host: &Inner,
    wire: &mut Wire,
    begin: PairingBegin,
    re: Option<RequestId>,
) -> Result<(), End> {
    let id = crypto::random().map(Bytes);
    let Ok(id) = id else {
        return Err(End::Refused(ErrorCode::InternalError, re));
    };
    let device = Device {
        id,
        joined_openly: begin.method == PairingMethod::Open,
        name: begin.device_name,
        public_key: begin.device_public_key,
        paired_at: unix_time(),
    };
    if host.store().add_device(device).is_err() {
        return Err(End::Refused(ErrorCode::InternalError, re));
    }
    let complete = PairingComplete { device_id: id };
    wire.send(HostMessage::PairingComplete(complete), re).await
}

async fn pair(
    host: &Inner,
    wire: &mut Wire,
    binding: &Binding<'_>,
    begin: PairingBegin,
    re: Option<RequestId>,
) -> Result<(), End> {
    let deadline = Instant::now() + pairing::LIFETIME;
    let key = *begin.device_public_key.as_bytes();
    let refuse = |code, re: &Option<RequestId>| End::Refused(code, re.clone());
    if !binding.pairing_signature_ok(&key, &begin.signature.0) {
        return Err(refuse(ErrorCode::AuthenticationFailed, &re));
    }

    let final_re = if let Some(proof) = begin.token_proof() {
        let token = host
            .pairing()
            .take_token()
            .map_err(|code| refuse(code, &re))?;
        if !binding.token_proof_ok(&token, &key, &proof.0) {
            return Err(refuse(ErrorCode::PairingRejected, &re));
        }
        if host.store().settings().approve_qr_pairing {
            let decision = host.pairing().ask(None).map_err(|code| refuse(code, &re))?;
            wait_for_approval(wire, decision, deadline, re.clone(), true).await?
        } else {
            re
        }
    } else {
        let host_nonce = crypto::random().map_err(|_| refuse(ErrorCode::InternalError, &re))?;
        let commitment = Bytes(crypto::commitment(binding.host, &key, &host_nonce));
        wire.send(HostMessage::PairingCommit(PairingCommit { commitment }), re)
            .await?;

        let reply = wire.receive_early(START_TIMEOUT).await?;
        let ClientMessage::PairingNonce(nonce) = reply.message else {
            return Err(refuse(ErrorCode::InvalidMessage, &reply.correlation));
        };
        let code =
            crypto::confirmation_code(binding.host, &key, &nonce.client_nonce.0, &host_nonce);
        let decision = host
            .pairing()
            .ask(Some(code))
            .map_err(|code| refuse(code, &reply.correlation))?;
        let challenge = PairingChallenge {
            host_nonce: Bytes(host_nonce),
        };
        wire.send(HostMessage::PairingChallenge(challenge), reply.correlation)
            .await?;
        wait_for_approval(wire, decision, deadline, None, false).await?
    };

    complete(host, wire, begin, final_re).await
}

/// Waits for the user on the host and, for code pairing, on the client too.
/// Returns the request that `pairing.complete` answers.
async fn wait_for_approval(
    wire: &mut Wire,
    mut decision: oneshot::Receiver<bool>,
    deadline: Instant,
    mut re: Option<RequestId>,
    mut client_approved: bool,
) -> Result<Option<RequestId>, End> {
    let mut host_approved = false;
    while !(host_approved && client_approved) {
        tokio::select! {
            () = sleep_until(deadline) => {
                return Err(End::Refused(ErrorCode::PairingExpired, re));
            }
            answer = &mut decision, if !host_approved => {
                if !answer.unwrap_or(false) {
                    return Err(End::Refused(ErrorCode::PairingRejected, re));
                }
                host_approved = true;
            }
            message = wire.receive(MAX_UNAUTHENTICATED_MESSAGE) => {
                let message = message?;
                if client_approved || !matches!(message.message, ClientMessage::PairingApprove(_)) {
                    return Err(End::Refused(ErrorCode::InvalidMessage, message.correlation));
                }
                client_approved = true;
                re = message.correlation;
            }
        }
    }
    Ok(re)
}

/// Clears the session from the host when it ends, for whatever reason.
struct SessionGuard<'a> {
    host: &'a Inner,
    id: OpaqueId,
}

impl Drop for SessionGuard<'_> {
    fn drop(&mut self) {
        self.host.transfers.end_session(&self.id);
        self.host.end_session(&self.id);
    }
}

async fn session(
    host: &Arc<Inner>,
    wire: &mut Wire,
    device: Device,
    peer: SocketAddr,
    re: Option<RequestId>,
) -> Result<(), End> {
    let internal = || End::Refused(ErrorCode::InternalError, None);
    let id = Bytes(crypto::random().map_err(|_| internal())?);
    let (close, mut closing) = mpsc::unbounded_channel();
    let (events, mut outgoing) = mpsc::unbounded_channel();
    let active = Active {
        session: id,
        device: device.id,
        name: device.name.as_str().to_owned(),
        address: peer.ip(),
        since: unix_time(),
        close,
    };
    host.begin_session(active)
        .map_err(|code| End::Refused(code, re.clone()))?;
    // Declared before the input, so held keys are released first.
    let _guard = SessionGuard { host, id };
    let mut state = Session {
        host,
        device: device.id,
        owner: Owner {
            session: id,
            events,
        },
        input: HeldInput::new(host.platform.clone()),
        window: Instant::now(),
        in_window: 0,
    };

    let ready = SessionReady {
        session_id: id,
        heartbeat_interval_ms: milliseconds(HEARTBEAT).ok_or_else(internal)?,
        timeout_ms: milliseconds(SESSION_TIMEOUT).ok_or_else(internal)?,
    };
    wire.send(HostMessage::SessionReady(ready), re).await?;
    let capabilities = host.capabilities().ok_or_else(internal)?;
    wire.send(HostMessage::Capabilities(capabilities), None)
        .await?;

    let mut violations = 0;
    let mut deadline = Instant::now() + SESSION_TIMEOUT;
    loop {
        tokio::select! {
            biased;
            reason = closing.recv() => {
                return Err(End::Closed(reason.unwrap_or(CloseReason::Shutdown)));
            }
            () = sleep_until(deadline) => return Err(End::Closed(CloseReason::Timeout)),
            Some(event) = outgoing.recv() => wire.send(event, None).await?,
            message = wire.receive(MAX_MESSAGE) => {
                deadline = Instant::now() + SESSION_TIMEOUT;
                let problem = match message {
                    Ok(request) => {
                        let re = request.correlation;
                        match state.handle(request.message).await {
                            Ok(Handled::Nothing) => None,
                            Ok(Handled::Reply(reply)) => {
                                wire.send(reply, re).await?;
                                None
                            }
                            Ok(Handled::Acknowledge) => {
                                if re.is_some() {
                                    wire.send(HostMessage::Ack(Empty {}), re).await?;
                                }
                                None
                            }
                            Ok(Handled::Revoked) => {
                                wire.send(HostMessage::Ack(Empty {}), re).await?;
                                return Ok(());
                            }
                            Ok(Handled::Closed) => return Ok(()),
                            Err(code) => Some((code, re)),
                        }
                    }
                    Err(End::Refused(code, re)) => Some((code, re)),
                    Err(end) => return Err(end),
                };
                if let Some((code, re)) = problem {
                    if matches!(code, ErrorCode::InvalidMessage | ErrorCode::RateLimited) {
                        violations += 1;
                    }
                    if violations >= MAX_VIOLATIONS || code == ErrorCode::MessageTooLarge {
                        return Err(End::Refused(code, re));
                    }
                    wire.send(error(code, None), re).await?;
                }
            }
        }
    }
}

fn milliseconds<const MIN: i64, const MAX: i64>(time: Duration) -> Option<Bounded<MIN, MAX>> {
    i64::try_from(time.as_millis()).ok().and_then(Bounded::new)
}

enum Handled {
    Nothing,
    Acknowledge,
    Reply(HostMessage),
    Revoked,
    Closed,
}

struct Session<'a> {
    host: &'a Arc<Inner>,
    device: OpaqueId,
    owner: Owner,
    input: HeldInput,
    window: Instant,
    in_window: u32,
}

impl Session<'_> {
    fn count_input(&mut self) -> Result<(), ErrorCode> {
        if self.window.elapsed() >= Duration::from_secs(1) {
            self.window = Instant::now();
            self.in_window = 0;
        }
        self.in_window += 1;
        // Report once for each second, not for every extra message.
        if self.in_window == MAX_INPUT_PER_SECOND + 1 {
            return Err(ErrorCode::RateLimited);
        }
        Ok(())
    }

    fn over_limit(&self) -> bool {
        self.in_window > MAX_INPUT_PER_SECOND
    }

    async fn handle(&mut self, message: ClientMessage) -> Result<Handled, ErrorCode> {
        use ClientMessage as C;
        if matches!(message, C::PointerMove(_) | C::PointerScroll(_)) {
            self.count_input()?;
            // Extra movement is dropped. Clicks and keys never are.
            if self.over_limit() {
                return Ok(Handled::Nothing);
            }
        }
        match message {
            C::Hello(_)
            | C::SessionStart(_)
            | C::PairingBegin(_)
            | C::PairingNonce(_)
            | C::PairingApprove(_) => Err(ErrorCode::InvalidMessage),
            C::Heartbeat(_) => Ok(Handled::Reply(HostMessage::Heartbeat(Empty {}))),
            C::SessionClose(_) => Ok(Handled::Closed),
            C::PairingRevoke(_) => {
                let removed = self.host.store().remove_device(&self.device);
                removed.map_err(|_| ErrorCode::InternalError)?;
                Ok(Handled::Revoked)
            }

            C::PointerMove(m) => {
                self.input
                    .move_pointer(m.dx.get() as i32, m.dy.get() as i32)?;
                Ok(Handled::Nothing)
            }
            C::PointerScroll(m) => {
                self.input.scroll(m.dx.get() as i32, m.dy.get() as i32)?;
                Ok(Handled::Nothing)
            }
            C::PointerButton(m) => {
                self.input.button(m.button, m.action)?;
                Ok(Handled::Acknowledge)
            }
            C::KeyboardText(m) => {
                self.input.insert_text(m.text.as_str())?;
                Ok(Handled::Acknowledge)
            }
            C::KeyboardKey(m) => {
                self.input.key(&m)?;
                Ok(Handled::Acknowledge)
            }

            C::ClipboardGetHost(_) => {
                let platform = self.host.platform.clone();
                let text = blocking(move || platform.read_text()).await?;
                if text.is_empty() {
                    return Err(ErrorCode::ClipboardEmpty);
                }
                let text =
                    ClipboardText::try_from(text).map_err(|_| ErrorCode::ClipboardTooLarge)?;
                Ok(Handled::Reply(HostMessage::ClipboardHostResult(
                    ClipboardContent { text },
                )))
            }
            C::ClipboardListHost(_) => {
                let platform = self.host.platform.clone();
                let (current, history) =
                    blocking(move || Ok((platform.read_text(), platform.read_history()))).await?;
                Ok(Handled::Reply(HostMessage::ClipboardHostList(
                    clipboard_list(current, history)?,
                )))
            }
            C::ClipboardSetHost(m) => {
                let platform = self.host.platform.clone();
                blocking(move || platform.write_text(m.text.as_str())).await?;
                let result = ClipboardResult::Written;
                Ok(Handled::Reply(HostMessage::ClipboardStatus(
                    ClipboardStatus { result },
                )))
            }

            C::TransferList(_) => {
                let files = self.host.offered_files();
                Ok(Handled::Reply(HostMessage::TransferListResult(
                    TransferListResult { files },
                )))
            }
            C::TransferOffer(m) => {
                let rules = self.host.receive_rules();
                let accept = self.host.transfers.offer_upload(
                    self.owner.clone(),
                    &m.name,
                    m.size,
                    m.conflict,
                    &rules,
                )?;
                Ok(Handled::Reply(HostMessage::TransferAccept(accept)))
            }
            C::TransferRequest(m) => {
                let path = self
                    .host
                    .shared_path(&m.file_id)
                    .ok_or(ErrorCode::FileNotFound)?;
                let accept = self
                    .host
                    .transfers
                    .offer_download(self.owner.clone(), &path)?;
                Ok(Handled::Reply(HostMessage::TransferAccept(accept)))
            }
            C::TransferCancel(m) => {
                self.host
                    .transfers
                    .cancel(&m.transfer_id, Some(&self.owner.session))?;
                Ok(Handled::Reply(HostMessage::TransferCancelled(m)))
            }
        }
    }
}

/// Puts the current text before older text, without repeats, up to the protocol's limits.
fn clipboard_list(
    current: Result<String, PlatformError>,
    history: Result<Option<Vec<String>>, PlatformError>,
) -> Result<ClipboardList, ErrorCode> {
    // Without a readable history the current text is still useful, and the reply says so.
    let history = history.ok().flatten();
    let has_history = history.is_some();
    let (current, problem) = match current {
        Ok(text) => (Some(text), ErrorCode::ClipboardEmpty),
        Err(error) => (None, ErrorCode::from(error)),
    };

    let mut seen = HashSet::new();
    let mut items = Vec::new();
    let mut bytes = 0;
    let mut omitted = 0;
    for text in current.into_iter().chain(history.unwrap_or_default()) {
        if text.is_empty() || !seen.insert(text.clone()) {
            continue;
        }
        let size = text.len();
        if items.len() == MAX_CLIPBOARD_ITEMS || bytes + size > MAX_CLIPBOARD_BYTES {
            omitted += 1;
            continue;
        }
        items.push(ClipboardText::try_from(text).map_err(|_| ErrorCode::ClipboardTooLarge)?);
        bytes += size;
    }
    if items.is_empty() {
        return Err(if omitted > 0 {
            ErrorCode::ClipboardTooLarge
        } else {
            problem
        });
    }
    Ok(ClipboardList {
        items,
        omitted: Bounded::new(omitted.min(1000)).ok_or(ErrorCode::InternalError)?,
        history: has_history,
    })
}

/// Runs a clipboard call that may wait for another program.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, PlatformError> + Send + 'static,
) -> Result<T, ErrorCode> {
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => result.map_err(ErrorCode::from),
        Err(_) => Err(ErrorCode::InternalError),
    }
}

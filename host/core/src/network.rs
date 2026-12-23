//! TLS listeners on local addresses only, HTTP routes and discovery.

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use axum::{
    Json, Router,
    body::Body,
    extract::{
        ConnectInfo, DefaultBodyLimit, Path, Request, State, WebSocketUpgrade,
        connect_info::Connected,
    },
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    serve::{IncomingStream, Listener},
};
use mdns_sd::{ServiceDaemon, ServiceInfo};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{Semaphore, mpsc},
    time::timeout,
};
use tokio_rustls::{TlsAcceptor, server::TlsStream};
use tokio_util::sync::CancellationToken;

use crate::{
    connection, crypto,
    host::Inner,
    protocol::{MAX_MESSAGE, OpaqueId, VERSION},
};

const REFRESH: Duration = Duration::from_secs(5);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_CONNECTIONS: usize = 64;
const SERVICE: &str = "_dexile._tcp.local.";

fn is_local(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local() || ip.is_loopback()
}

/// Local addresses to listen on, and whether an untrusted network was skipped.
fn wanted_addresses(host: &Inner) -> (BTreeSet<Ipv4Addr>, bool) {
    let mut wanted = BTreeSet::from([Ipv4Addr::LOCALHOST]);
    if host.loopback_only {
        return (wanted, false);
    }
    let allow_all = host.store().settings().allow_public_networks;
    // If trust cannot be determined, treat every network as untrusted.
    let untrusted = host.platform.untrusted_adapters().ok();
    let mut skipped = false;
    for interface in if_addrs::get_if_addrs().unwrap_or_default() {
        let IpAddr::V4(ip) = interface.ip() else {
            continue;
        };
        if !is_local(ip) || ip.is_loopback() {
            continue;
        }
        let trusted = untrusted.as_ref().is_some_and(|names| {
            !names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(adapter_name(&interface)))
        });
        if allow_all || trusted {
            wanted.insert(ip);
        } else if !ip.is_link_local() {
            skipped = true;
        }
    }
    (wanted, skipped)
}

#[cfg(windows)]
fn adapter_name(interface: &if_addrs::Interface) -> &str {
    &interface.adapter_name
}

#[cfg(not(windows))]
fn adapter_name(interface: &if_addrs::Interface) -> &str {
    &interface.name
}

/// Keeps listeners and discovery in step with the network and the settings.
pub async fn run(host: Arc<Inner>, stop: CancellationToken) {
    let mut listeners: BTreeMap<Ipv4Addr, CancellationToken> = BTreeMap::new();
    let mut port = 0;
    let mut discovery = Discovery::default();
    loop {
        let settings_port = host.port();
        if port != settings_port {
            port = settings_port;
            for token in std::mem::take(&mut listeners).into_values() {
                token.cancel();
            }
        }
        let (wanted, skipped) = wanted_addresses(&host);
        listeners.retain(|ip, token| {
            let keep = wanted.contains(ip) && !token.is_cancelled();
            if !keep {
                token.cancel();
            }
            keep
        });
        let mut failed = false;
        for ip in wanted {
            if listeners.contains_key(&ip) {
                continue;
            }
            match TcpListener::bind((ip, port)).await {
                Ok(listener) => {
                    let token = stop.child_token();
                    if let Ok(address) = listener.local_addr() {
                        host.set_bound(address);
                    }
                    tokio::spawn(serve(host.clone(), listener, token.clone()));
                    listeners.insert(ip, token);
                }
                Err(error) => {
                    failed = true;
                    tracing::warn!(kind = ?error.kind(), "could not listen on a local address");
                }
            }
        }
        let addresses: Vec<_> = listeners
            .keys()
            .copied()
            .filter(|ip| !ip.is_loopback())
            .collect();
        discovery.update(&host, &addresses, port);
        host.set_network(addresses, skipped, failed);

        tokio::select! {
            () = stop.cancelled() => break,
            () = host.network_changed.notified() => {}
            () = tokio::time::sleep(REFRESH) => {}
        }
    }
    discovery.stop();
}

#[derive(Default)]
struct Discovery {
    daemon: Option<ServiceDaemon>,
    advertised: (Vec<Ipv4Addr>, u16, bool),
}

impl Discovery {
    /// Discovery is a convenience. If it fails, manual connection still works.
    fn update(&mut self, host: &Inner, addresses: &[Ipv4Addr], port: u16) {
        let open = host.store().settings().open_to_connect;
        let wanted = (addresses.to_vec(), port, open);
        if self.advertised == wanted {
            return;
        }
        self.stop();
        self.advertised = wanted;
        if addresses.is_empty() {
            return;
        }
        if self.advertise(host, addresses, port, open).is_err() {
            tracing::warn!("automatic discovery is not available");
        }
    }

    fn advertise(
        &mut self,
        host: &Inner,
        addresses: &[Ipv4Addr],
        port: u16,
        open: bool,
    ) -> Result<(), mdns_sd::Error> {
        let id = crypto::encode(&host.identity.fingerprint);
        let version = VERSION.to_string();
        let properties = [
            ("v", version.as_str()),
            ("os", host.platform.os()),
            ("id", &id[..16]),
            ("open", if open { "1" } else { "0" }),
        ];
        let addresses: Vec<IpAddr> = addresses.iter().copied().map(IpAddr::V4).collect();
        let machine = format!("dexile-{}.local.", hex(&host.identity.fingerprint[..6]));
        let service = ServiceInfo::new(
            SERVICE,
            &host.platform.host_name(),
            &machine,
            &addresses[..],
            port,
            &properties[..],
        )?;
        let daemon = ServiceDaemon::new()?;
        daemon.register(service)?;
        self.daemon = Some(daemon);
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(daemon) = self.daemon.take() {
            // Shutting down also withdraws the service.
            let _ = daemon.shutdown();
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Hands finished TLS connections to the HTTP server.
struct TlsListener {
    local: SocketAddr,
    connections: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
}

impl Listener for TlsListener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.connections.recv().await {
            Some(connection) => connection,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        Ok(self.local)
    }
}

#[derive(Clone, Copy)]
struct Peer(SocketAddr);

impl Connected<IncomingStream<'_, TlsListener>> for Peer {
    fn connect_info(stream: IncomingStream<'_, TlsListener>) -> Self {
        Self(*stream.remote_addr())
    }
}

async fn serve(host: Arc<Inner>, listener: TcpListener, stop: CancellationToken) {
    let Ok(local) = listener.local_addr() else {
        return stop.cancel();
    };
    let (sender, connections) = mpsc::channel(16);
    let router = router(host.clone()).into_make_service_with_connect_info::<Peer>();
    let server = axum::serve(TlsListener { local, connections }, router);
    let accept = accept(
        listener,
        TlsAcceptor::from(host.identity.tls.clone()),
        sender,
    );
    tokio::select! {
        () = stop.cancelled() => {}
        () = accept => {}
        _ = server.into_future() => {}
    }
    stop.cancel();
}

async fn accept(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    sender: mpsc::Sender<(TlsStream<TcpStream>, SocketAddr)>,
) {
    let handshakes = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    loop {
        let Ok(permit) = handshakes.clone().acquire_owned().await else {
            return;
        };
        let (stream, peer) = match listener.accept().await {
            Ok(connection) => connection,
            Err(_) => {
                // Often temporary, such as too many open sockets.
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let (acceptor, sender) = (acceptor.clone(), sender.clone());
        tokio::spawn(async move {
            let _permit = permit;
            // Input must not wait to be grouped into larger packets.
            let _ = stream.set_nodelay(true);
            if let Ok(Ok(stream)) = timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await {
                let _ = sender.send((stream, peer)).await;
            }
        });
    }
}

fn router(host: Arc<Inner>) -> Router {
    Router::new()
        .route("/v1/health", get(health))
        .route("/v1/ws", get(websocket))
        .route("/v1/transfers/{id}", get(download).put(upload))
        .layer(DefaultBodyLimit::disable())
        .layer(middleware::from_fn(check_origin))
        .with_state(host)
}

/// Stops web pages from reaching the host through the user's browser. Only
/// addresses are accepted, so a hostile name cannot be pointed at this computer.
async fn check_origin(request: Request, next: Next) -> Response {
    let headers = request.headers();
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
    let host = text(header::HOST);
    let host_ok = host.is_some_and(|host| {
        host.parse::<SocketAddr>()
            .map(|address| address.ip())
            .or_else(|_| host.parse())
            .is_ok_and(|ip: IpAddr| matches!(ip, IpAddr::V4(ip) if is_local(ip)))
    });
    let origin_ok = !headers.contains_key(header::ORIGIN)
        || text(header::ORIGIN).and_then(|origin| origin.strip_prefix("https://")) == host;
    if host_ok && origin_ok {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({ "status": "ok", "supported_versions": [VERSION] }))
}

async fn websocket(
    State(host): State<Arc<Inner>>,
    ConnectInfo(Peer(peer)): ConnectInfo<Peer>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade
        .max_message_size(MAX_MESSAGE)
        .max_frame_size(MAX_MESSAGE)
        .on_upgrade(move |socket| connection::run(host, socket, peer))
}

fn transfer_id(text: &str) -> Option<OpaqueId> {
    serde_json::from_value(text.into()).ok()
}

async fn upload(
    State(host): State<Arc<Inner>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    match transfer_id(&id) {
        Some(id) => host.transfers.clone().receive(id, headers, body).await,
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn download(
    State(host): State<Arc<Inner>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    match transfer_id(&id) {
        Some(id) => host.transfers.clone().send(id, headers).await,
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

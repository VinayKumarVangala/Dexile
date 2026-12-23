//! Runs a real host on this computer's loopback address and talks to it over TLS.
#![allow(clippy::unwrap_used)] // A panic is how a test fails.

use std::{fs, net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use dexile_core::{Config, Host};
use dexile_platform::testing::{FakePlatform, InputEvent};
use dexile_platform::{ClipboardAdapter, Key, PlatformError, PointerButton};
use futures_util::{SinkExt, StreamExt};
use ring::{
    digest, hmac,
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};
use rustls::{
    ClientConfig, DigitallySignedStruct, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_rustls::{TlsConnector, client::TlsStream};
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::Message};

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn unb64(value: &Value) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(value.as_str().unwrap()).unwrap()
}

/// Accepts any certificate. The tests compare fingerprints themselves.
#[derive(Debug)]
struct AnyCertificate;

impl ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        panic!("TLS 1.2 must not be used")
    }
    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ECDSA_NISTP256_SHA256]
    }
}

async fn tls(address: SocketAddr) -> TlsStream<TcpStream> {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate))
        .with_no_client_auth();
    let stream = TcpStream::connect(address).await.unwrap();
    let name = ServerName::from(address.ip());
    TlsConnector::from(Arc::new(config))
        .connect(name, stream)
        .await
        .unwrap()
}

struct Setup {
    host: Host,
    fake: Arc<FakePlatform>,
    address: SocketAddr,
    folder: TempDir,
}

impl Setup {
    async fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let fake = Arc::new(FakePlatform::default());
        let host = Host::start(Self::config(&folder), fake.clone()).unwrap();
        let address = loop {
            if let Some(address) = host.bound_address() {
                break address;
            }
            sleep(Duration::from_millis(10)).await;
        };
        Self {
            host,
            fake,
            address,
            folder,
        }
    }

    fn config(folder: &TempDir) -> Config {
        Config {
            data_folder: folder.path().join("data"),
            default_receive_folder: folder.path().join("received"),
            port: Some(0),
            loopback_only: true,
        }
    }

    fn received(&self, name: &str) -> PathBuf {
        self.folder.path().join("received").join(name)
    }

    fn token(&self) -> Vec<u8> {
        let text = self.host.snapshot().pairing.unwrap().qr_text;
        let token = text.split("&t=").nth(1).unwrap().split('&').next().unwrap();
        URL_SAFE_NO_PAD.decode(token).unwrap()
    }

    async fn client(&self) -> Client {
        let url = format!("wss://{}/v1/ws", self.address);
        let (socket, _) = client_async(url, tls(self.address).await).await.unwrap();
        let mut client = Client {
            socket,
            challenge: Vec::new(),
            next: 0,
        };
        let hello = json!({
            "supported_versions": [1], "client_kind": "cli",
            "client_name": "Test", "client_version": "1"
        });
        let ack = client.ask("hello", hello).await;
        assert_eq!(
            unb64(&ack["payload"]["host_fingerprint"]),
            self.host.fingerprint()
        );
        client.challenge = unb64(&ack["payload"]["challenge"]);
        client
    }

    /// Pairs a new phone with the QR token.
    async fn pair(&self) -> Phone {
        self.host.open_pairing().unwrap();
        let mut phone = Phone::new();
        let mut client = self.client().await;
        let proof = phone.token_proof(self, &client, &self.token());
        let reply = client
            .ask("pairing.begin", phone.begin(self, &client, Some(proof)))
            .await;
        assert_eq!(reply["type"], "pairing.complete", "{reply}");
        phone.id = unb64(&reply["payload"]["device_id"]);
        phone
    }

    async fn session(&self, phone: &Phone) -> Client {
        let mut client = self.client().await;
        let reply = client
            .ask("session.start", phone.start(self, &client))
            .await;
        assert_eq!(reply["type"], "session.ready", "{reply}");
        assert_eq!(client.receive().await.unwrap()["type"], "capabilities");
        client
    }
}

struct Phone {
    key: EcdsaKeyPair,
    id: Vec<u8>,
}

impl Phone {
    fn new() -> Self {
        let random = SystemRandom::new();
        let algorithm = &ECDSA_P256_SHA256_FIXED_SIGNING;
        let document = EcdsaKeyPair::generate_pkcs8(algorithm, &random).unwrap();
        let key = EcdsaKeyPair::from_pkcs8(algorithm, document.as_ref(), &random).unwrap();
        Self {
            key,
            id: vec![0; 16],
        }
    }

    fn public(&self) -> &[u8] {
        self.key.public_key().as_ref()
    }

    fn sign(&self, message: &[u8]) -> String {
        b64(self
            .key
            .sign(&SystemRandom::new(), message)
            .unwrap()
            .as_ref())
    }

    fn message(label: &[u8], setup: &Setup, client: &Client, subject: &[u8]) -> Vec<u8> {
        [label, &setup.host.fingerprint(), &client.challenge, subject].concat()
    }

    fn token_proof(&self, setup: &Setup, client: &Client, token: &[u8]) -> String {
        let message = Self::message(b"dexile-token-v1\0", setup, client, self.public());
        b64(hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, token), &message).as_ref())
    }

    fn begin(&self, setup: &Setup, client: &Client, proof: Option<String>) -> Value {
        let message = Self::message(b"dexile-pair-v1\0", setup, client, self.public());
        let mut begin = json!({
            "method": "code", "device_name": "Phone",
            "device_public_key": b64(self.public()), "signature": self.sign(&message)
        });
        if let Some(proof) = proof {
            begin["method"] = "qr".into();
            begin["token_proof"] = proof.into();
        }
        begin
    }

    fn start(&self, setup: &Setup, client: &Client) -> Value {
        let message = Self::message(b"dexile-session-v1\0", setup, client, &self.id);
        json!({ "device_id": b64(&self.id), "signature": self.sign(&message) })
    }
}

struct Client {
    socket: WebSocketStream<TlsStream<TcpStream>>,
    challenge: Vec<u8>,
    next: u32,
}

impl Client {
    async fn send(&mut self, kind: &str, id: Option<&str>, payload: Value) {
        let mut message = json!({ "v": 1, "type": kind, "payload": payload });
        if let Some(id) = id {
            message["id"] = id.into();
        }
        self.socket
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }

    /// The next message, or `None` when the host closed the connection.
    async fn receive(&mut self) -> Option<Value> {
        loop {
            match timeout(Duration::from_secs(10), self.socket.next())
                .await
                .unwrap()
            {
                Some(Ok(Message::Text(text))) => return Some(serde_json::from_str(&text).unwrap()),
                Some(Ok(Message::Close(_)) | Err(_)) | None => return None,
                _ => {}
            }
        }
    }

    /// Sends a request and returns its reply, skipping unrelated messages.
    async fn ask(&mut self, kind: &str, payload: Value) -> Value {
        self.next += 1;
        let id = format!("r{}", self.next);
        self.send(kind, Some(&id), payload).await;
        loop {
            let message = self
                .receive()
                .await
                .expect("the host closed the connection");
            if message["re"] == id.as_str() {
                return message;
            }
        }
    }

    async fn ask_error(&mut self, kind: &str, payload: Value) -> String {
        let reply = self.ask(kind, payload).await;
        assert_eq!(reply["type"], "error", "{reply}");
        reply["payload"]["code"].as_str().unwrap().to_owned()
    }

    async fn wait_for(&mut self, kind: &str) -> Value {
        loop {
            let message = self
                .receive()
                .await
                .expect("the host closed the connection");
            if message["type"] == kind {
                return message;
            }
        }
    }
}

/// Sends one raw HTTP request and returns the status and body.
async fn http(address: SocketAddr, head: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut stream = tls(address).await;
    let head = format!("{head}\r\nConnection: close\r\n\r\n");
    stream.write_all(head.as_bytes()).await.unwrap();
    // The host may refuse and close before reading the whole body.
    let _ = stream.write_all(body).await;
    let _ = stream.flush().await;
    let mut reply = Vec::new();
    let _ = timeout(Duration::from_secs(10), stream.read_to_end(&mut reply))
        .await
        .unwrap();
    let split = reply
        .windows(4)
        .position(|part| part == b"\r\n\r\n")
        .unwrap();
    let status = std::str::from_utf8(&reply[9..12]).unwrap().parse().unwrap();
    (status, reply[split + 4..].to_vec())
}

fn transfer_head(setup: &Setup, method: &str, accept: &Value, length: usize) -> String {
    let payload = &accept["payload"];
    format!(
        "{method} /v1/transfers/{} HTTP/1.1\r\nHost: {}\r\nAuthorization: Dexile-Ticket {}\r\nContent-Length: {length}",
        payload["transfer_id"].as_str().unwrap(),
        setup.address,
        payload["ticket"].as_str().unwrap(),
    )
}

async fn upload(
    setup: &Setup,
    client: &mut Client,
    name: &str,
    conflict: &str,
    data: &[u8],
) -> u16 {
    let offer = json!({ "name": name, "size": data.len(), "conflict": conflict });
    let accept = client.ask("transfer.offer", offer).await;
    assert_eq!(accept["type"], "transfer.accept", "{accept}");
    http(
        setup.address,
        &transfer_head(setup, "PUT", &accept, data.len()),
        data,
    )
    .await
    .0
}

async fn eventually(what: &str, check: impl Fn() -> bool) {
    for _ in 0..200 {
        if check() {
            return;
        }
        sleep(Duration::from_millis(20)).await;
    }
    panic!("timed out waiting: {what}");
}

#[tokio::test]
async fn qr_pairing_then_input_and_clipboard() {
    let setup = Setup::new().await;
    let phone = setup.pair().await;
    let snapshot = setup.host.snapshot();
    assert!(snapshot.pairing.is_none(), "pairing closes after success");
    assert_eq!(snapshot.devices.len(), 1);

    let mut client = setup.session(&phone).await;
    assert_eq!(setup.host.snapshot().connected.unwrap().name, "Phone");
    client
        .send("pointer.move", None, json!({ "dx": 5, "dy": -3 }))
        .await;
    let click = json!({ "button": "left", "action": "click" });
    assert_eq!(client.ask("pointer.button", click).await["type"], "ack");
    assert_eq!(
        client
            .ask("keyboard.text", json!({ "text": "नमस्ते 👋" }))
            .await["type"],
        "ack"
    );
    let button = |pressed| InputEvent::Button {
        button: PointerButton::Left,
        pressed,
    };
    assert_eq!(
        setup.fake.events(),
        [
            InputEvent::Move { dx: 5, dy: -3 },
            button(true),
            button(false),
            InputEvent::Text("नमस्ते 👋".into())
        ]
    );

    assert_eq!(
        client.ask_error("clipboard.get_host", json!({})).await,
        "clipboard_empty"
    );
    let reply = client
        .ask("clipboard.set_host", json!({ "text": "from phone" }))
        .await;
    assert_eq!(reply["payload"]["result"], "written");
    let reply = client.ask("clipboard.get_host", json!({})).await;
    assert_eq!(reply["payload"]["text"], "from phone");
    setup.fake.write_text(&"é".repeat(131_073)).unwrap();
    assert_eq!(
        client.ask_error("clipboard.get_host", json!({})).await,
        "clipboard_too_large"
    );
}

#[tokio::test]
async fn clipboard_list_has_current_text_then_history() {
    let setup = Setup::new().await;
    let phone = setup.pair().await;
    let mut client = setup.session(&phone).await;
    let ask = "clipboard.list_host";
    assert_eq!(client.ask_error(ask, json!({})).await, "clipboard_empty");

    setup.fake.write_text("now").unwrap();
    let reply = client.ask(ask, json!({})).await;
    let only_current = json!({ "items": ["now"], "omitted": 0, "history": false });
    assert_eq!(reply["payload"], only_current);

    let history = ["now", "older", "", "older", "oldest"];
    setup
        .fake
        .set_history(Some(history.map(String::from).to_vec()));
    let reply = client.ask(ask, json!({})).await;
    let all = json!({ "items": ["now", "older", "oldest"], "omitted": 0, "history": true });
    assert_eq!(reply["payload"], all);

    // Text that does not fit is counted, never cut short.
    let large = "x".repeat(262_144);
    setup
        .fake
        .set_history(Some(vec![large.clone(), "small".into()]));
    let reply = client.ask(ask, json!({})).await;
    let without_large = json!({ "items": ["now", "small"], "omitted": 1, "history": true });
    assert_eq!(reply["payload"], without_large);
    let many = (0..60).map(|n| n.to_string()).collect();
    setup.fake.set_history(Some(many));
    let reply = client.ask(ask, json!({})).await;
    assert_eq!(reply["payload"]["items"].as_array().unwrap().len(), 50);
    assert_eq!(reply["payload"]["omitted"], 11);

    setup.fake.set_history(None);
    setup.fake.write_text(&format!("{large}x")).unwrap();
    assert_eq!(
        client.ask_error(ask, json!({})).await,
        "clipboard_too_large"
    );
    setup
        .fake
        .fail_with(Some(PlatformError::ClipboardUnavailable));
    assert_eq!(
        client.ask_error(ask, json!({})).await,
        "clipboard_unavailable"
    );
}

#[tokio::test]
async fn code_pairing_needs_both_approvals() {
    for approve in [true, false] {
        let setup = Setup::new().await;
        setup.host.open_pairing().unwrap();
        let phone = Phone::new();
        let mut client = setup.client().await;
        let commit = client
            .ask("pairing.begin", phone.begin(&setup, &client, None))
            .await;
        let nonce = [7; 32];
        let reply = client
            .ask("pairing.nonce", json!({ "client_nonce": b64(&nonce) }))
            .await;
        let host_nonce = unb64(&reply["payload"]["host_nonce"]);

        let print = setup.host.fingerprint();
        let sha = |parts: &[&[u8]]| digest::digest(&digest::SHA256, &parts.concat());
        let expected = sha(&[b"dexile-commit-v1\0", &print, phone.public(), &host_nonce]);
        assert_eq!(unb64(&commit["payload"]["commitment"]), expected.as_ref());
        let hash = sha(&[
            b"dexile-code-v1\0",
            &print,
            phone.public(),
            &nonce,
            &host_nonce,
        ]);
        let number = u32::from_be_bytes(hash.as_ref()[..4].try_into().unwrap()) % 1_000_000;
        let attempt = setup.host.snapshot().pairing.unwrap().attempt.unwrap();
        assert_eq!(attempt.code.unwrap(), format!("{number:06}"));

        client.send("pairing.approve", Some("a"), json!({})).await;
        sleep(Duration::from_millis(100)).await;
        assert!(
            setup.host.snapshot().devices.is_empty(),
            "the phone alone cannot approve"
        );
        setup.host.decide_pairing(approve);
        let reply = client.receive().await.unwrap();
        assert_eq!(reply["re"], "a");
        assert_eq!(setup.host.snapshot().devices.len(), usize::from(approve));
        if approve {
            assert_eq!(reply["type"], "pairing.complete");
        } else {
            assert_eq!(reply["payload"]["code"], "pairing_rejected");
        }
    }
}

#[tokio::test]
async fn refuses_everyone_who_is_not_paired() {
    let setup = Setup::new().await;
    let stranger = Phone::new();

    for (kind, payload) in [
        (
            "pointer.button",
            json!({ "button": "left", "action": "click" }),
        ),
        ("clipboard.get_host", json!({})),
        ("clipboard.list_host", json!({})),
        ("transfer.list", json!({})),
    ] {
        let mut client = setup.client().await;
        assert_eq!(client.ask_error(kind, payload).await, "not_authenticated");
        assert!(client.receive().await.is_none(), "the connection closes");
    }
    let mut client = setup.client().await;
    let begin = stranger.begin(&setup, &client, None);
    assert_eq!(
        client.ask_error("pairing.begin", begin).await,
        "pairing_not_active"
    );
    let mut client = setup.client().await;
    let start = stranger.start(&setup, &client);
    assert_eq!(
        client.ask_error("session.start", start).await,
        "authentication_failed"
    );

    // A paired phone's old signature does not work on a new connection.
    let phone = setup.pair().await;
    let old = setup.client().await;
    let replayed = phone.start(&setup, &old);
    let mut client = setup.client().await;
    assert_eq!(
        client.ask_error("session.start", replayed).await,
        "authentication_failed"
    );
    assert!(setup.fake.events().is_empty());
}

#[tokio::test]
async fn qr_token_works_once() {
    let setup = Setup::new().await;
    setup.host.open_pairing().unwrap();
    let token = setup.token();
    let phone = Phone::new();
    let mut client = setup.client().await;
    let proof = phone.token_proof(&setup, &client, &[0; 32]);
    let begin = phone.begin(&setup, &client, Some(proof));
    assert_eq!(
        client.ask_error("pairing.begin", begin).await,
        "pairing_rejected"
    );

    // Even the correct token is now used up.
    let mut client = setup.client().await;
    let proof = phone.token_proof(&setup, &client, &token);
    let begin = phone.begin(&setup, &client, Some(proof));
    assert_eq!(
        client.ask_error("pairing.begin", begin).await,
        "pairing_rejected"
    );
}

#[tokio::test]
async fn held_input_is_released_when_the_connection_drops() {
    let setup = Setup::new().await;
    let phone = setup.pair().await;
    let mut client = setup.session(&phone).await;
    let press = json!({ "button": "left", "action": "press" });
    client.ask("pointer.button", press).await;
    let shift = json!({ "key": "shift", "action": "press", "modifiers": [] });
    client.ask("keyboard.key", shift).await;
    drop(client);
    eventually("input is released", || setup.fake.events().len() == 4).await;
    let released = [
        InputEvent::Key {
            key: Key::Shift,
            pressed: false,
        },
        InputEvent::Button {
            button: PointerButton::Left,
            pressed: false,
        },
    ];
    assert_eq!(setup.fake.events()[2..], released);
    eventually("the session ends", || {
        setup.host.snapshot().connected.is_none()
    })
    .await;
}

#[tokio::test]
async fn silent_client_times_out() {
    let setup = Setup::new().await;
    let phone = setup.pair().await;
    let mut client = setup.session(&phone).await;
    let press = json!({ "button": "right", "action": "press" });
    client.ask("pointer.button", press).await;
    let end = client.receive().await.unwrap();
    assert_eq!(end["payload"]["reason"], "timeout");
    eventually("input is released", || setup.fake.events().len() == 2).await;
}

#[tokio::test]
async fn one_controller_and_immediate_revocation() {
    let setup = Setup::new().await;
    let (first, second) = (setup.pair().await, setup.pair().await);
    let mut active = setup.session(&first).await;
    let mut other = setup.client().await;
    let start = second.start(&setup, &other);
    assert_eq!(
        other.ask_error("session.start", start).await,
        "session_busy"
    );

    // The same phone may take over after losing its connection.
    let mut again = setup.session(&first).await;
    assert_eq!(
        active.wait_for("session.close").await["payload"]["reason"],
        "replaced"
    );
    assert_eq!(again.ask("heartbeat", json!({})).await["type"], "heartbeat");

    let id = setup.host.snapshot().devices[0].id;
    setup.host.revoke(&id).unwrap();
    assert_eq!(
        again.wait_for("session.close").await["payload"]["reason"],
        "revoked"
    );
    let mut client = setup.client().await;
    let start = first.start(&setup, &client);
    assert_eq!(
        client.ask_error("session.start", start).await,
        "authentication_failed"
    );
}

#[tokio::test]
async fn identity_and_pairing_survive_a_restart() {
    let setup = Setup::new().await;
    let phone = setup.pair().await;
    let print = setup.host.fingerprint();
    let Setup {
        host, fake, folder, ..
    } = setup;
    host.shut_down().await;

    let host = Host::start(Setup::config(&folder), fake.clone()).unwrap();
    while host.bound_address().is_none() {
        sleep(Duration::from_millis(10)).await;
    }
    let address = host.bound_address().unwrap();
    assert_eq!(host.fingerprint(), print);
    let setup = Setup {
        host,
        fake,
        address,
        folder,
    };
    setup.session(&phone).await;

    fs::write(setup.folder.path().join("data/identity.key"), b"damaged").unwrap();
    assert!(Host::start(Setup::config(&setup.folder), setup.fake.clone()).is_err());
}

#[tokio::test]
async fn uploads_are_complete_and_never_overwrite_silently() {
    let setup = Setup::new().await;
    let phone = setup.pair().await;
    let mut client = setup.session(&phone).await;
    let data: Vec<u8> = (0..3_000_000_u32).map(|n| n as u8).collect();

    assert_eq!(
        upload(&setup, &mut client, "a.bin", "fail", &data).await,
        204
    );
    let done = client.wait_for("transfer.complete").await;
    assert_eq!(done["payload"]["bytes"], data.len());
    assert_eq!(fs::read(setup.received("a.bin")).unwrap(), data);

    let offer = json!({ "name": "a.bin", "size": 1, "conflict": "fail" });
    assert_eq!(
        client.ask_error("transfer.offer", offer).await,
        "file_conflict"
    );
    assert_eq!(
        upload(&setup, &mut client, "a.bin", "rename", b"new").await,
        204
    );
    assert_eq!(fs::read(setup.received("a (1).bin")).unwrap(), b"new");
    assert_eq!(fs::read(setup.received("a.bin")).unwrap(), data);
    assert_eq!(
        upload(&setup, &mut client, "a.bin", "replace", b"").await,
        204
    );
    assert_eq!(fs::read(setup.received("a.bin")).unwrap(), b"");

    for (name, size, code) in [
        ("big", 3_u64 << 30, "file_too_large"),
        ("big", 3 << 29, "insufficient_space"),
        ("a:b", 1, "invalid_file_name"),
        ("../a", 1, "invalid_message"),
    ] {
        let offer = json!({ "name": name, "size": size, "conflict": "fail" });
        client.send("transfer.offer", Some("x"), offer).await;
        assert_eq!(
            client.wait_for("error").await["payload"]["code"],
            code,
            "{name}"
        );
    }
}

#[tokio::test]
async fn failed_uploads_leave_nothing_behind() {
    let setup = Setup::new().await;
    let phone = setup.pair().await;
    let mut client = setup.session(&phone).await;
    let offer = json!({ "name": "part.bin", "size": 1000, "conflict": "fail" });
    let empty = || fs::read_dir(setup.received("")).unwrap().next().is_none();

    // Wrong ticket, then wrong length, then a used ticket.
    let accept = client.ask("transfer.offer", offer.clone()).await;
    let head = transfer_head(&setup, "PUT", &accept, 1000);
    let ticket = accept["payload"]["ticket"].as_str().unwrap();
    let forged = head.replace(ticket, &b64(&[0; 32]));
    assert_eq!(http(setup.address, &forged, &[1; 1000]).await.0, 401);
    let short = transfer_head(&setup, "PUT", &accept, 10);
    assert_eq!(http(setup.address, &short, &[1; 10]).await.0, 400);
    assert_eq!(http(setup.address, &head, &[1; 1000]).await.0, 401);
    assert!(empty());

    // The connection drops half way.
    let accept = client.ask("transfer.offer", offer.clone()).await;
    let mut stream = tls(setup.address).await;
    let head = transfer_head(&setup, "PUT", &accept, 1000) + "\r\n\r\n";
    stream.write_all(head.as_bytes()).await.unwrap();
    stream.write_all(&[1; 500]).await.unwrap();
    stream.flush().await.unwrap();
    eventually("the part file exists", || !empty()).await;
    drop(stream);
    eventually("the part file is deleted", empty).await;

    // The client cancels half way.
    let accept = client.ask("transfer.offer", offer).await;
    let mut stream = tls(setup.address).await;
    let head = transfer_head(&setup, "PUT", &accept, 1000) + "\r\n\r\n";
    stream.write_all(head.as_bytes()).await.unwrap();
    stream.write_all(&[1; 500]).await.unwrap();
    stream.flush().await.unwrap();
    eventually("the part file exists", || !empty()).await;
    let id = json!({ "transfer_id": accept["payload"]["transfer_id"] });
    assert_eq!(
        client.ask("transfer.cancel", id).await["type"],
        "transfer.cancelled"
    );
    eventually("the part file is deleted", empty).await;
}

#[tokio::test]
async fn downloads_only_what_the_user_shared() {
    let setup = Setup::new().await;
    let phone = setup.pair().await;
    let mut client = setup.session(&phone).await;
    let data: Vec<u8> = (0..500_000_u32).map(|n| (n * 7) as u8).collect();
    let path = setup.folder.path().join("report.pdf");
    fs::write(&path, &data).unwrap();
    let list = client.ask("transfer.list", json!({})).await;
    assert_eq!(list["payload"]["files"], json!([]));

    setup.host.share_files(vec![path.clone()]).unwrap();
    let list = client.ask("transfer.list", json!({})).await;
    let file = &list["payload"]["files"][0];
    assert_eq!(
        (&file["name"], &file["size"]),
        (&json!("report.pdf"), &json!(500_000))
    );
    let request = json!({ "file_id": file["file_id"] });
    let accept = client.ask("transfer.request", request.clone()).await;
    let head = transfer_head(&setup, "GET", &accept, 0);
    let (status, body) = http(setup.address, &head, b"").await;
    assert_eq!(status, 200);
    assert!(body == data, "the content matches");
    client.wait_for("transfer.complete").await;

    setup.host.stop_sharing(&setup.host.snapshot().shared[0].id);
    assert_eq!(
        client.ask_error("transfer.request", request).await,
        "file_not_found"
    );
}

#[tokio::test]
async fn http_requests_from_web_pages_are_refused() {
    let setup = Setup::new().await;
    let a = setup.address;
    let get = |host: String, extra: &str| format!("GET /v1/health HTTP/1.1\r\nHost: {host}{extra}");
    assert_eq!(http(a, &get(a.to_string(), ""), b"").await.0, 200);
    let own = format!("\r\nOrigin: https://{a}");
    assert_eq!(http(a, &get(a.to_string(), &own), b"").await.0, 200);
    let other = "\r\nOrigin: https://example.com";
    assert_eq!(http(a, &get(a.to_string(), other), b"").await.0, 403);
    assert_eq!(
        http(a, &get("rebind.example.com".into(), ""), b"").await.0,
        403
    );
}

#[tokio::test]
async fn settings_can_be_saved_before_the_first_transfer() {
    let setup = Setup::new().await;
    let folder = setup.folder.path().join("received");
    assert!(!folder.exists());

    let mut settings = setup.host.snapshot().settings;
    settings.approve_qr_pairing = true;
    setup.host.change_settings(settings.clone()).unwrap();
    assert!(folder.is_dir());
    assert!(setup.host.snapshot().settings.approve_qr_pairing);

    settings.port = 80;
    assert!(setup.host.change_settings(settings.clone()).is_err());
    settings.port = 47823;
    settings.receive_folder = "relative".into();
    assert!(setup.host.change_settings(settings).is_err());
}

#[tokio::test]
async fn open_pairing_works_only_while_it_is_on() {
    let setup = Setup::new().await;
    let mut phone = Phone::new();
    let open = async |phone: &Phone| {
        let mut client = setup.client().await;
        let mut begin = phone.begin(&setup, &client, None);
        begin["method"] = "open".into();
        client.ask("pairing.begin", begin).await
    };
    let refused = open(&phone).await;
    assert_eq!(refused["payload"]["code"], "pairing_not_active");

    let mut settings = setup.host.snapshot().settings;
    assert!(!settings.open_to_connect, "it is off by default");
    settings.open_to_connect = true;
    setup.host.change_settings(settings.clone()).unwrap();

    // The device must still prove that it holds its key.
    let mut client = setup.client().await;
    let mut forged = phone.begin(&setup, &client, None);
    forged["method"] = "open".into();
    forged["signature"] = phone.sign(b"something else").into();
    let code = client.ask_error("pairing.begin", forged).await;
    assert_eq!(code, "authentication_failed");
    assert!(setup.host.snapshot().devices.is_empty());

    let reply = open(&phone).await;
    assert_eq!(reply["type"], "pairing.complete", "{reply}");
    phone.id = unb64(&reply["payload"]["device_id"]);
    assert!(setup.host.snapshot().devices[0].joined_openly);

    // Turning it off keeps this device and refuses new ones.
    settings.open_to_connect = false;
    setup.host.change_settings(settings).unwrap();
    setup.session(&phone).await;
    let refused = open(&Phone::new()).await;
    assert_eq!(refused["payload"]["code"], "pairing_not_active");
    assert_eq!(setup.host.snapshot().devices.len(), 1);
}

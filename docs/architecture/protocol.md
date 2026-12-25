# DEXILE Protocol, Version 1

Status: draft for review. The schemas in `protocol/schemas/v1/` define message shapes; this document defines
behaviour. Examples and cryptographic test vectors are in `protocol/examples/v1/`. All implementations must pass both.

## Endpoints

The default port is 47823 (TCP) and is configurable. Everything uses TLS 1.3. There is no plaintext listener.

| Endpoint | Authentication | Purpose |
| --- | --- | --- |
| `GET /v1/health` | None | Returns `{"status":"ok","supported_versions":[1]}` and nothing else |
| `GET /v1/ws` | Established in the connection | WebSocket for all messages |
| `PUT /v1/transfers/{transfer_id}` | Transfer ticket | Upload file content |
| `GET /v1/transfers/{transfer_id}` | Transfer ticket | Download file content |
| `GET /` | None | Web client files, from Phase 6. Not available yet |

The host rejects requests whose `Host` header is not a local IPv4 address. If an `Origin` header is
present, it must match the host's own origin. Native clients send no `Origin`.

## Discovery

The host advertises `_dexile._tcp.local` with TXT values `v` (highest protocol version), `os` and `id` (first 16
characters of the host fingerprint). `open` is `1` while the host is open to connect. These values are unauthenticated hints. A match on `id` never replaces checking
the full fingerprint.

## Envelope

Each WebSocket message is one UTF-8 JSON object in a text frame. Binary frames are rejected.

```json
{ "v": 1, "type": "clipboard.get_host", "id": "r1", "payload": {} }
```

- `id` is set by the client when it expects a reply and must be unique among its outstanding requests.
- `re` is set by the host on a reply and repeats that `id`.
- Unknown fields and types are rejected. Additions need a new protocol version.
- Before authentication a message may be at most 8 KiB; afterwards, 2 MiB.
- Strings containing unpaired UTF-16 surrogates are invalid.

## Encoding and cryptography

Binary values are base64url without padding.

| Value | Definition |
| --- | --- |
| Host fingerprint | SHA-256 of the DER SubjectPublicKeyInfo in the host's TLS certificate, whose key is ECDSA P-256 |
| Device public key | Uncompressed P-256 point, 65 bytes |
| Signature | ECDSA P-256 with SHA-256, raw `r‖s`, 64 bytes. Android must convert from DER |
| Nonces, challenges, tokens, tickets | 32 bytes from the operating system's secure random source |

Below, `label(x)` is the ASCII text followed by one zero byte and `‖` is concatenation. Every other field has a fixed
length, so the inputs are unambiguous.

| Name | Construction |
| --- | --- |
| Pairing signature | `sign(label("dexile-pair-v1") ‖ host_fingerprint ‖ challenge ‖ device_public_key)` |
| Session signature | `sign(label("dexile-session-v1") ‖ host_fingerprint ‖ challenge ‖ device_id)` |
| QR token proof | `HMAC-SHA256(token, label("dexile-token-v1") ‖ host_fingerprint ‖ challenge ‖ device_public_key)` |
| Commitment | `SHA-256(label("dexile-commit-v1") ‖ host_fingerprint ‖ device_public_key ‖ host_nonce)` |
| Confirmation code | First 4 bytes of `SHA-256(label("dexile-code-v1") ‖ host_fingerprint ‖ device_public_key ‖ client_nonce ‖ host_nonce)` as a big-endian integer, modulo 1,000,000, shown as six digits |

Native clients **must** use the fingerprint calculated from the TLS connection, not the value in `hello.ack`, and
must disconnect if the two differ. Browsers cannot read it; see `security.md`.

## Connection start

1. The client sends `hello` with its supported versions.
2. The host replies `hello.ack` with the chosen version, its fingerprint and a fresh challenge. If no version
   matches, it replies `error` with `unsupported_version` and closes.
3. The client sends either `session.start` or `pairing.begin`. Anything else gets `not_authenticated`.

A connection that has not authenticated or begun pairing within 10 seconds is closed. A challenge is valid only for
its own connection and for one attempt.

## Pairing

Except for open pairing, pairing works only while the user has the pairing screen open on the host. One attempt runs at a time and an attempt
expires after 120 seconds. After five failed attempts the host closes the pairing screen.

### QR

The QR text is `dexile://pair?v=1&p=<port>&f=<fingerprint>&t=<token>&h=<address>`, with up to four `h` values. The
token is single-use and expires after 120 seconds. The app reads this only through its own scanner and does not
register the `dexile` scheme, so other apps cannot receive or inject links.

1. The client connects and checks the TLS fingerprint against `f` before sending anything.
2. After `hello`, it sends `pairing.begin` with `method: "qr"`, its signature and the token proof.
3. The host checks both, consumes the token, stores the device and replies `pairing.complete`.

Displaying the code is the user's confirmation. The host then shows the new device with a Revoke button. A setting
can require an extra approval click.

### Confirmation code

1. The client sends `pairing.begin` with `method: "code"`.
2. The host checks the signature, chooses its nonce and replies `pairing.commit`.
3. The client chooses its nonce and sends `pairing.nonce`.
4. The host replies `pairing.challenge`, revealing its nonce.
5. The client checks the commitment, and disconnects if it is wrong. Both sides show the six-digit code.
6. The user confirms the match on the client, which sends `pairing.approve`, and also approves on the host.
7. When both have happened, the host stores the device and replies `pairing.complete`.

### Open

This works only while the user has turned on **Open to connect** on the host. It is off by default.

1. The client sends `pairing.begin` with `method: "open"`. If the setting is off, the host replies `pairing_not_active`.
2. The host checks the signature, stores the device and replies `pairing.complete`. Nobody approves it.

The client pins the host key that it saw, and later sessions are checked like any others. The client must not use this
method unless the host advertises `open` or has refused code pairing with `pairing_not_active` at an address that the
user typed. The host refuses it with `permission_denied` once 50 devices are paired.

After `pairing.complete` the host closes the connection. The client reconnects and starts a normal session.

### Removal

`pairing.revoke`, sent in an authenticated session, removes the sending device only. The host replies `ack` and
closes. Revoking on the host ends that device's session immediately.

## Session

1. The client sends `session.start` with its `device_id` and session signature.
2. The host verifies it and replies `session.ready`, then sends `capabilities`. An unknown device, revoked device and
   bad signature all give the same `authentication_failed` error.
3. The client sends `heartbeat` at the given interval; the host replies `heartbeat`. Defaults: every 2 seconds, with
   a 6-second timeout applied by both sides.
4. Either side may send `session.close`.

A session belongs to one connection and cannot be resumed. Reconnecting always signs a new challenge. By default one
client is active at a time and another gets `session_busy`. The same device may replace its own session, which it needs
after losing its connection.

However a session ends, the host first releases every key and button that it holds down, then cancels its transfers.

`capabilities` lists the operations that work on this host, plus limits. Clients disable controls for false flags.
The host still checks each request and replies `unsupported_capability` where needed. `ack` is the reply to requests
that have no other result.

## Input

| Message | Reply | Behaviour |
| --- | --- | --- |
| `pointer.move` | None | Relative movement. The client applies sensitivity, then the computer applies its own pointer speed |
| `pointer.button` | `ack` if `id` is present | `press` is held until `release` or session end |
| `pointer.scroll` | None | 120 units is one wheel notch. Positive `dy` scrolls up, positive `dx` scrolls right |
| `keyboard.text` | `ack` | Inserts Unicode text. Line feed and tab become Enter and Tab. No other control characters |
| `keyboard.key` | `ack` | Key by name. `modifiers` apply around this action only |

Clients send at most one `pointer.move` per display frame, adding movements together. While disconnected or congested
they discard movement instead of queueing it. The host accepts up to 250 movement and scroll
messages per second and drops the rest. Clicks and keys are never dropped.

An `ack` means the operating system accepted the input. It does not prove that the focused application used it. If
the host can tell that the target blocks input, it replies `input_restricted`.

Media keys require `media.controls`. Presentation mode uses `page_down`, `page_up` and `b` and requires
`presentation.controls`.

## Clipboard

| Message | Reply |
| --- | --- |
| `clipboard.get_host` | `clipboard.host_result` with text |
| `clipboard.list_host` | `clipboard.host_list` with `items`, `omitted` and `history` |
| `clipboard.set_host` | `clipboard.status` with `written`, sent only after the write succeeded |

Text is limited to 262,144 UTF-8 bytes. The schema limits characters, so implementations must also check bytes. Text
over the limit is refused with `clipboard_too_large` and never cut short. The host never sends clipboard content
unless asked.

`clipboard.list_host` returns the current text first, then older text from the computer's own clipboard history, newest
first and without repeats. `history` is `false` when the computer keeps no history or does not allow reading it, so only
the current text can be listed. A list has 1 to 50 items and at most 262,144 UTF-8 bytes in total. Items that do not fit
are left out whole and counted in `omitted`. With no text to list, the reply is an error such as `clipboard_empty`. The
host keeps no history of its own.

## Files

Control messages use the WebSocket; content uses HTTPS.

| Step | Upload to host | Download from host |
| --- | --- | --- |
| 1 | `transfer.offer` with name, size and conflict choice | `transfer.list`, answered by `transfer.list_result` |
| 2 | Host checks everything and replies `transfer.accept` | `transfer.request` with a `file_id`, answered by `transfer.accept` |
| 3 | `PUT` the content | `GET` the content |
| 4 | Host sends `transfer.progress`, then `transfer.complete` | Same |

- The HTTP request carries `Authorization: Dexile-Ticket <ticket>`. A ticket works once, for one transfer, in the
  session that created it, and must be used within 30 seconds. It never appears in a URL.
- An upload's `Content-Length` must equal the offered size. The host stops reading at that size.
- The name in `transfer.accept` is the final name, which may differ after `rename`.
- With `conflict: "fail"`, an existing file gives `file_conflict`. The client then asks the user and may offer again
  with `rename` or `replace`. The host repeats the check when it finishes writing.
- `transfer.cancel` stops a transfer, deletes temporary data and is answered with `transfer.cancelled`. The host
  sends the same message without `re` if its own user cancels.
- Listings contain names and sizes, never host paths. Interrupted transfers restart; version 1 cannot resume them.

## Errors

`error` carries a stable `code`, a readable `message` and `retryable`. Messages never contain tokens, clipboard text,
typed text or host paths. Clients choose behaviour by `code` only.

| Group | Codes |
| --- | --- |
| Protocol | `unsupported_version`, `invalid_message`, `message_too_large`, `rate_limited`, `internal_error` |
| Access | `not_authenticated`, `authentication_failed`, `permission_denied`, `session_expired`, `session_busy` |
| Pairing | `pairing_not_active`, `pairing_busy`, `pairing_expired`, `pairing_rejected` |
| Capability and input | `unsupported_capability`, `input_restricted`, `input_failed` |
| Clipboard | `clipboard_empty`, `clipboard_unsupported_format`, `clipboard_too_large`, `clipboard_unavailable` |
| Files | `file_not_found`, `file_conflict`, `file_too_large`, `invalid_file_name`, `insufficient_space`, `transfer_not_found`, `transfer_interrupted` |

The host closes the connection after `unsupported_version`, `message_too_large`, any failed authentication or pairing
attempt, and five `invalid_message` or `rate_limited` errors in a session. Refused transfer requests over HTTPS carry the
same codes as `{"code": "..."}`.

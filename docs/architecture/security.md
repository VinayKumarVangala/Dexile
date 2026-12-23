# Security Design

Status: reviewed and accepted by the maintainer on 23 December 2026.

## What is protected

- Control of the computer's mouse and keyboard
- Clipboard and typed text
- Files on both devices
- The host's TLS private key and each device's signing key

## Trust boundaries

| Boundary | Rule |
| --- | --- |
| Local network to host | Untrusted. Everything is validated; only health and web client files are public |
| Paired client to host | Authenticated but limited to its permissions and to the protocol's operations |
| Host window to host core | Trusted, in-process only. Approval, revocation and settings have no network endpoint |
| Discovery data | Untrusted hint |

## Threats and responses

| Threat | Response |
| --- | --- |
| Eavesdropping | TLS 1.3 only |
| Interception during QR pairing | The client pins the fingerprint from the QR code before sending data |
| Interception during code pairing | The host commits to its nonce before seeing the client's. An attacker gets one guess in a million per user-approved attempt |
| Fake host after pairing | The fingerprint is pinned. A change stops the connection and needs the user to verify |
| Replayed login | Each connection has a fresh challenge |
| Login relayed through another host | The signature includes the host fingerprint observed by a native client |
| Photographed QR code | Single-use, 120 seconds, new device shown with Revoke; optional extra approval |
| Guessing or prompt spam | Pairing only while its screen is open, one attempt at a time, five failures close it |
| Stolen phone | Revoke on the host. The device key is in Android Keystore and cannot be exported |
| Malicious website in the user's browser | `Host` and `Origin` checks, plus required device signature |
| Stuck keys after a lost connection | Host tracks and releases held input on every kind of session end |
| Path traversal and overwrite | Clients send a name only; host picks the folder, validates and never replaces without a choice |
| Disk or memory exhaustion | Limits on message size, rate, file size and free space; streamed content |
| Dangerous received files | Never opened automatically; marked on Windows as coming from another computer |

## Secrets

| Secret | Storage |
| --- | --- |
| Host TLS private key | Encrypted with Windows DPAPI for the current user |
| Device signing key | Android Keystore; non-exportable browser key for the web client |
| Pairing tokens and transfer tickets | Memory only |

The host stores only public keys for paired devices.

## Network exposure

The host listens only on private, link-local and loopback addresses, and never on a network Windows marks as Public
unless the user allows it. It does not configure routers or port forwarding. The installer's firewall rule covers
private networks only.

## Logging

Logs are structured and never contain typed text, key names, clipboard content, file contents, file names, tokens,
tickets or signatures. Tests check this with marker values. There is no telemetry.

## Known limits

- **Web client:** a browser cannot check the host fingerprint for the app. The user must accept a certificate warning,
  and someone who intercepts that first visit could supply a modified page. Pairing codes do not fix this. The web
  client is therefore less secure than Android and must say so. It may be disabled in host settings.
- **Compromised devices:** malware already on either device is out of scope.
- **Open to connect:** while this host setting is on, anyone on the same network can pair without approval and then
  control the computer. The first connection also cannot detect interception, because nobody compares a code. Traffic is
  still encrypted and device keys are still checked. It is off by default, the host shows a warning while it is on, and
  devices that joined this way are marked. Turning it off stops new devices but keeps those already paired.
- **Typed control:** a paired device can do whatever a keyboard and mouse can do. Pairing is a high-trust action.
- **Clipboard history:** a paired device can ask for the text in Windows clipboard history, not only the current text.
  Windows leaves out items that a program, such as a password manager, marks as private.
- **Restricted targets:** Windows blocks input to elevated apps and the secure desktop. DEXILE does not bypass this.

## Accepted decisions

- [x] QR pairing without an extra approval click is acceptable as the default
- [x] Six digits and five attempts are acceptable
- [x] The web client's weaker trust is acceptable for a beta
- [x] One device identity has all permissions in the first release

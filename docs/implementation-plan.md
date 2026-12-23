# DEXILE Implementation Plan

Source: `docs/requirements/SRS.md` (SRS v1.0, 23 December 2026). Status: approved 23 December 2026. Phase 0 in progress.

## 1. Starting point

Before Phase 0 the repository held a small Node.js prototype: `server.js`, `filetransfer.js`, `client.html` and `package.json`.
It did not match the SRS architecture (Rust host, Kotlin/Compose Android app, TypeScript web client) and had
problems that the SRS explicitly prohibits:

| Finding | Location | Conflicts with |
| --- | --- | --- |
| Input and file messages are handled without checking that the client authenticated | `server.js`, `handleMessage` | SEC-04 |
| The auth code is printed on an unauthenticated HTTP page | `server.js`, `initializeServer` | SEC-02, FR-CONN-03 |
| Remote file name is joined directly to the target path, allowing traversal and silent overwrite | `server.js`, `handleFileTransfer` | FR-FILE-05, FR-FILE-06 |
| Every keystroke is logged | `server.js`, `handleKeyboard` | SEC-08 |
| Traffic is plain `ws://`, on all interfaces | `server.js`, `client.html` | SEC-01, SEC-09 |
| Whole files are sent as one base64 message | `server.js`, `client.html` | FR-FILE-07 |
| `filetransfer.js` is never used by the server | `filetransfer.js` | - |

The prototype was removed in Phase 0 rather than ported. It stays available in Git history. Its touch
gesture handling may be a useful reference for the web client.

## 2. Technical decisions

Recorded in `docs/decisions/README.md`.

| Area | Decision | Reason |
| --- | --- | --- |
| Host core | Rust workspace; `tokio`, `axum`, `rustls`, `serde` | Direction set by SRS 5.1; one server for WebSocket and HTTP |
| Host UI | Tauri 2 shell: tray icon, pairing, devices, settings | Lightweight, launches without a terminal, builds the Windows installer. Core never depends on it |
| Host administration | In-process only, never a network endpoint | A remote client cannot approve itself or change settings |
| Windows input | `SendInput` through the `windows` crate; `KEYEVENTF_UNICODE` for text | FR-KEY-05: text does not depend on keyboard layout |
| Host secrets | TLS private key protected with Windows DPAPI | SEC-03 |
| Android | Kotlin, Compose, OkHttp, `NsdManager`, Android Keystore; proposed `minSdk` 26 | Native APIs where possible |
| QR scanning | CameraX + ZXing | ML Kit reports usage metrics to Google, which sits badly with SEC-07 |
| Web | TypeScript, React, Vite; bundle served by the host | Same origin as the API; no cloud backend |
| Messages | JSON over WSS, defined by JSON Schema in `protocol/schemas/` | Easy to inspect; the same examples test all three codebases |
| File data | HTTPS streaming; WebSocket carries offer, accept, progress and cancel | See conflict 1 in section 6 |

### 2.1 Pairing and trust

This is the highest-risk design, so it is written and reviewed before any client code.

1. On first run the host creates a self-signed certificate. Its public-key fingerprint is the host identity.
2. The client creates a P-256 key pair in Android Keystore. The private key never leaves the phone.
3. **QR path:** the code holds the endpoint, host fingerprint and a random single-use token that expires in about
   two minutes. The client pins the fingerprint before sending anything.
4. **Manual or discovered path:** no fingerprint is known in advance, so both screens show a short code derived from
   the host key, client key and fresh values from both sides. The host commits to its value before
   seeing the client's, so an interceptor cannot search for a matching code. The user compares the codes and approves on the host.
5. The host stores the client's public key, name and permissions. There is no reusable shared secret to steal.
6. Every reconnect signs a fresh challenge bound to the host identity, then receives a new short-lived session.
7. If the host fingerprint changes, the client stops and asks the user to verify. It never accepts silently.

mDNS data is only a hint for finding a host. It is never used as proof of identity.

### 2.2 Session rules

- One active controller by default; the policy is configurable. Many devices may be paired.
- Heartbeat with a short timeout. The host tracks every held key and button and releases them on disconnect,
  timeout, revoke or shutdown.
- Clients merge pointer movement per display frame and drop it when the connection is congested or down. Movement
  is never queued for later.
- Bind only to local interfaces, and check the `Host` and `Origin` headers so other websites cannot reach the host
  through the user's browser.
- Message size, rate and numeric limits are enforced at the host boundary.

## 3. Target layout

As in SRS 13.1, with the host split into crates:

```text
protocol/   schemas/  examples/ (valid and invalid, used by all test suites)
host/       core/  platform/{api,windows,linux,macos}/  app/ (Tauri)  packaging/
android/    app/
web/        src/  tests/
tests/      integration/  compatibility/
docs/       requirements/  architecture/  setup/  decisions/
```

`host/core` depends only on the `InputAdapter` and `ClipboardAdapter` traits in `platform/api`. Unimplemented
platforms return a precise `unsupported_capability` error, never a false success.

## 4. Phases

Phases run in order. Each ends only when its exit check passes and the SRS 15.3 definition of done is met. Use one
branch and pull request per phase, or per slice where a phase is large.

### Phase 0: Foundation

1. Move the SRS to `docs/requirements/SRS.md`; remove the prototype; add `.gitignore`.
2. Write `protocol.md`, `security.md` (threat model), `overview.md` and `platform-support.md`.
3. Write schemas and examples for every message family in Appendix A, plus stable error codes.
4. Create the Rust workspace: protocol types, validation, adapter traits, fake adapters for tests.
5. Create Android and web skeletons that parse the shared protocol examples.
6. Add CI for formatting, lint, tests, schema checks and builds of all three components.
7. Write `README`, `AGENTS`, `CONTRIBUTING`, `SECURITY`, `CODE_OF_CONDUCT` and the development guide.

**Exit:** all components build in CI, all three validate the same examples, and the security design is reviewed.

### Phase 1: Pairing and session

*FR-CONN-01 to 08, FR-EXTRA-03, FR-MOUSE-06 (states), SEC-01 to 04, SEC-06, SEC-09*

1. Host: TLS identity, pairing, device store, session lifecycle, capabilities, heartbeat.
2. A command-line test client, so the host can be tested without a phone.
3. Host UI: QR code, approval prompt, paired devices, connected indicator, one-action disconnect and revoke.
4. mDNS advertising and Android discovery, with manual address entry.
5. Android: host list, QR scan, code comparison, reconnect, Forget device, changed-identity warning.
6. Firewall guidance.

**Exit:** pair and reconnect on real Wi-Fi and a hotspot. Expired, reused and revoked credentials are rejected.

### Phase 2: Mouse

*FR-MOUSE-01 to 07, FR-KEY-06 (buttons), SEC-10, NFR-PERF-01/02*

1. Windows pointer, button and scroll adapter, including multiple monitors and display scaling.
2. Held-button tracking and release.
3. Android touchpad: tap, two-finger scroll, drag lock with a visible release button, visible click buttons.
4. Sensitivity and gesture threshold settings; portrait and landscape layouts.
5. Measure latency and record a target.

**Exit:** mouse acceptance tests pass on Windows, including a connection drop during a drag.

### Phase 3: Keyboard, presentation and media

*FR-KEY-01 to 07, FR-EXTRA-01/02*

1. Unicode text insertion and a separate special-key path.
2. Android text field using the native keyboard with an explicit Send action.
3. Special keys, modifiers and shortcut panel.
4. Presentation and media controls, which reuse the key path.
5. In-app explanation of restricted targets. Windows can silently block input to elevated windows, so the host
   should detect this where it can and report it.

**Exit:** emoji, accented and non-Latin text arrive correctly, and no modifier stays held after a disconnect.

### Phase 4: Clipboard

*FR-CLIP-01 to 09, SEC-08*

1. Windows plain-text clipboard adapter with a size limit and specific errors.
2. Get PC Clipboard, preview, Copy to phone clipboard, Clear.
3. Send Phone Clipboard, read only when tapped.
4. Clear the preview when the session ends. Test that logs never contain clipboard text.

**Exit:** both directions work on request only; empty, locked and non-text clipboards give clear errors.

### Phase 5: Files

*FR-FILE-01 to 09, NFR-PERF-03, NFR-REL-02*

1. Host receive folder and size limit, plus a list of files the user chose to share.
2. Upload: validate the name, check size and free space, stream to a temporary file, then move atomically.
3. Windows name checks: reserved names, trailing dots, alternate data streams, links out of the folder.
4. Conflict choice of rename (default), replace after confirmation, or cancel.
5. Download through the Android document picker.
6. Progress, speed, cancellation and clean-up after interruption or restart.

**Exit:** large files transfer with flat memory use, and path attack tests fail safely.

### Phase 6: Web client and release

*SRS 4.2, 11, 13.2 and 14*

1. Web client: pairing, touchpad, text, clipboard, files, status.
2. Windows installer with Start Menu entry, optional startup, firewall rule for private networks and clean uninstall;
   portable build if practical.
3. Signed APK and tagged release workflow with checksums.
4. Accessibility pass, security review, user documentation and screenshots.

**Exit:** every MVP criterion in SRS 15.2 is checked on a clean Windows machine and a real phone; public beta published.

### Phase 7: Linux and macOS

Input, clipboard, secret storage and packaging adapters. Linux needs separate X11 and Wayland investigation because
Wayland restricts synthetic input. macOS needs Accessibility permission and, for smooth installation, notarisation.

**Exit:** each platform passes its own compatibility and security tests.

## 5. Testing

| Layer | Approach |
| --- | --- |
| Protocol | Shared valid and invalid examples run in Rust, Kotlin and TypeScript |
| Host core | Unit tests with fake adapters and a controllable clock for expiry and timeouts |
| Integration | Test client against a real host over TLS: authentication, reconnect, clipboard, files |
| Security | Unauthenticated, expired, replayed, oversized and malformed requests; path traversal |
| Windows adapter | Runs in an interactive desktop session; anything CI cannot cover becomes a written manual checklist |
| Android and web | Unit tests for gestures and state; UI tests for main flows; real-device checks at each exit |

## 6. PRD gaps and conflicts

| # | Issue | Proposed resolution |
| --- | --- | --- |
| 1 | SRS 5.1 puts file transfer on HTTP, but Appendix A lists `transfer.chunk` | Use HTTP and drop `transfer.chunk`; Appendix A is described as suggestive |
| 2 | Presentation, media and host status (FR-EXTRA-01 to 03) are in no delivery phase | Status in Phase 1, the others in Phase 3 |
| 3 | The web client is required but absent from the MVP criteria | Build it in Phase 6 as SRS 16 says; keep the protocol honest from Phase 0 with shared examples |
| 4 | Browsers cannot pin a self-signed certificate or use mDNS | Test early in Phase 1. Expect a browser certificate warning and manual address entry; document both |
| 5 | No default port, file size limit or minimum Android version is given | Decide in Phase 0 and make the port and limit configurable |

Other risks: Android 17 introduces a runtime permission for local-network access, so confirm its effect on discovery
and connections before choosing `targetSdk`. An unsigned Windows installer will trigger SmartScreen warnings.

## 7. Toolchain on this machine

| Tool | Status |
| --- | --- |
| Node 24, npm 11, JDK 17, GitHub CLI | Installed |
| Android Studio, SDK platforms 34 to 37, `adb` | Installed; `ANDROID_HOME` is not set and `adb` is not on `PATH` |
| Rust | **Missing**; needed for Phase 0 |
| Visual Studio C++ tools and Windows SDK | **Not detected** (Build Tools 2026 is present without the C++ workload); needed by Rust on Windows |

A release signing key for Android is needed by Phase 6. It must be created and held by the maintainer, outside Git.

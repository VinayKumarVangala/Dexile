DEXILE

Mobile-to-Computer Remote Control & Device Utility

SOFTWARE REQUIREMENTS SPECIFICATION

Version 1.0 \| 23 December 2026 \| Status: Baseline requirements

A practical implementation reference for developers and AI-assisted
engineering tools.

# Document Control

| Field \| Value \|

| --- \| --- \|

| Project name \| DEXILE \|

| Document \| Software Requirements Specification (SRS) \|

| Version \| 1.0 \|

| Primary target \| Android mobile client + Windows desktop host \|

| Planned compatibility \| Android, Windows, Linux, macOS; browser-based
  client \|

| Repository model \| One public source repository with
  platform-specific release artifacts \|

| Intended readers \| Developers, maintainers, testers, and AI agentic
  IDEs \|

| Requirement language \| "MUST" is mandatory; "SHOULD" is recommended;
  "MAY" is optional. \|

# Contents

1.  Purpose and product scope

2.  Product goals and non-goals

3.  Users and primary use cases

4.  Supported platforms and distribution

5.  System architecture and technology direction

6.  Functional requirements

7.  Connection and pairing workflow

8.  Clipboard behaviour and constraints

9.  File transfer requirements

10. Security and privacy requirements

11. UX and accessibility requirements

12. Non-functional requirements

13. Repository and engineering requirements

14. Build, release and installation

15. Testing and acceptance criteria

16. Delivery phases

17. Agentic IDE implementation instructions

18. Risks, constraints and decisions

# 1. Purpose and Product Scope

DEXILE is a cross-platform utility that allows a user to control a
computer from an Android phone over a local wireless network. The phone
provides a touchpad, keyboard input, clipboard actions, and two-way file
transfer. A companion host application runs on the computer and performs
the operating-system-specific actions.

DEXILE will be delivered as a source repository that can be cloned and
run by developers, and as downloadable release artifacts for end users.
Windows is the first desktop implementation target. Linux and macOS
compatibility must be supported by the architecture and added through
platform adapters. A browser-based client is also required, but it must
use the same host protocol and must not be represented as capable of
operating system functions that browsers do not permit.

The product is not intended to stream or mirror the computer display in
its initial scope. It is an input, clipboard, and file-transfer utility.

# 2. Product Goals and Non-Goals

## 2.1 Goals

Provide responsive mouse/touchpad control from an Android phone.

Send text using the phone's native on-screen keyboard and provide common
keyboard keys and shortcuts.

Allow an explicit user action on the phone to retrieve the current
computer clipboard and display it in the mobile app.

Support deliberate clipboard transfer in both directions while
respecting Android and desktop OS clipboard restrictions.

Transfer files in both directions with progress, cancellation, and clear
destination handling.

Make pairing straightforward through local discovery and QR-code or
confirmation-based pairing.

Publish APK and desktop installers/packages through GitHub Releases.

Allow developers to clone the repository and run documented development
commands.

Keep the transport protocol and host capabilities reusable by native and
browser clients.

## 2.2 Non-goals for initial releases

Remote desktop video streaming, screen sharing, or full remote desktop
viewing.

Internet relay infrastructure or remote access across unrelated
networks.

Unattended remote administration or hidden background control.

Cloud account, user registration, subscription, or centralised user data
storage.

Remote execution of arbitrary shell commands.

Automatic reading of the mobile clipboard in the background.

A public hosted web service. The web client is initially a locally
served or developer-run client connecting to a paired host.

# 3. Users and Primary Use Cases

| Use case \| Expected behaviour \|

| --- \| --- \|

| Personal workstation control \| User pairs a phone with their own
  computer and uses it as a mouse and keyboard. \|

| Presentation control \| User moves the pointer, clicks, scrolls, and
  uses next/previous or media shortcuts. \|

| Text entry \| User focuses a text field on the computer and types
  using the phone's native keyboard. \|

| Clipboard retrieval \| User taps a dedicated clipboard action and
  views the computer's clipboard on the phone. \|

| File handoff \| User selects files on either device and transfers them
  to the other device. \|

| Developer setup \| Developer clones the repository, installs
  documented prerequisites, and runs the relevant client and host. \|

| Public installation \| User downloads the correct artifact for their
  operating system from GitHub Releases. \|

# 4. Supported Platforms and Distribution

## 4.1 Platform support

| Platform \| Role \| Initial support expectation \|

| --- \| --- \| --- \|

| Android \| Native remote client \| MUST be implemented in the first
  functional release; APK distributed through GitHub Releases. \|

| Windows 10/11 \| Desktop host \| MUST be the first fully supported
  host; installer and portable/developer run option. \|

| Linux \| Desktop host \| Architecture MUST support it; implement after
  Windows using a Linux-specific adapter and package. \|

| macOS \| Desktop host \| Architecture MUST support it; implement after
  Windows using a macOS-specific adapter and package. \|

| Modern desktop browser \| Web remote client \| MUST be maintained as a
  separate client; connect to a running host using the shared protocol.
  \|

## 4.2 Distribution artifacts

Android: signed release APK. Document installation and Android's
unknown-app installation prompt where applicable.

Windows: installer (preferred) and, where practical, portable package.
Include the host service and required runtime dependencies.

Linux: package format selected and documented for the target
distributions (for example AppImage or .deb); do not claim universal
compatibility without testing.

macOS: signed/notarised distribution when signing credentials are
available; otherwise document Gatekeeper implications for unsigned
builds.

Web: source and build instructions in the repository; optionally publish
a static web build. The web client must not require a separate cloud
backend for local-network operation.

# 5. System Architecture and Technology Direction

## 5.1 Architectural model

Use a client-host architecture. The Android app, browser app, and future
desktop control clients communicate with a DEXILE Host running on the
computer. The host owns privileged operating-system integration. The
client must not attempt to emulate host functionality directly.

| Component \| Recommended direction \| Responsibilities \|

| --- \| --- \| --- \|

| Android client \| Kotlin + Jetpack Compose \| Touchpad gestures,
  native text input, clipboard UI, file picker, discovery, pairing,
  session UI. \|

| Desktop host \| Rust core with platform-specific modules; lightweight
  desktop shell if needed \| Network server, pairing, input injection,
  clipboard adapter, file transfer, host settings and tray/status UI. \|

| Web client \| TypeScript + a maintained web UI framework \| Browser
  touchpad, text entry, clipboard request/display, file upload/download,
  pairing and session status. \|

| Transport \| WebSocket for interactive events; HTTP for file transfer
  and health/metadata endpoints \| Low-latency bidirectional events and
  resumable/streamed file operations. \|

| Discovery \| mDNS/DNS-SD with manual address fallback \| Find DEXILE
  hosts on the local network. \|

| Build automation \| GitHub Actions \| Build, test, package and attach
  artifacts to versioned releases. \|

## 5.2 Important architecture rules

Define a versioned protocol specification before implementing
client-specific message handling.

Keep OS-specific input and clipboard code behind interfaces such as
InputAdapter and ClipboardAdapter.

Keep transport, authentication, session management, and feature logic
independent of the UI framework.

Use a single host process per computer and allow multiple paired devices
to be stored, while applying a configurable active-session policy.

Do not assume the monitor is a network endpoint. The computer connected
to the monitor is the host.

The browser client and Android client must use the same documented
protocol and capability negotiation.

## 5.3 Proposed host modules

| Module \| Contract \|

| --- \| --- \|

| discovery \| Advertise host service on the local network and expose a
  manual connection fallback. \|

| pairing_auth \| Create, approve, revoke, and validate device pairing
  credentials. \|

| session \| Create/close sessions, heartbeat, reconnect, and track
  client capabilities. \|

| input \| Translate validated pointer, button, scroll, text, and key
  events into OS input. \|

| clipboard \| Read/write clipboard through the OS adapter subject to
  permissions and explicit user actions. \|

| transfer \| Manage upload/download, destination selection, progress,
  cancellation, and file validation. \|

| api_protocol \| Validate and route versioned WebSocket and HTTP
  messages. \|

| settings \| Persist host configuration, paired-device records, and
  user-selected preferences. \|

| platform \| Windows/Linux/macOS implementations and capability
  reporting. \|

# 6. Functional Requirements

## 6.1 Mouse and touchpad

FR-MOUSE-01: The mobile client MUST provide a touchpad surface that
moves the host pointer based on finger movement.

FR-MOUSE-02: The client MUST support left-click, right-click,
double-click, and vertical scrolling.

FR-MOUSE-03: Two-finger scrolling SHOULD be supported. Gesture
thresholds and sensitivity MUST be configurable.

FR-MOUSE-04: The client SHOULD support click-and-hold/drag, with an
obvious way to release the held button.

FR-MOUSE-05: Pointer events MUST be sent over a persistent low-latency
session connection.

FR-MOUSE-06: The UI MUST show disconnected, connecting, and connected
states and must not silently queue stale pointer movements.

FR-MOUSE-07: The host MUST validate pointer values and reject malformed
or out-of-range event data.

## 6.2 Keyboard and text entry

FR-KEY-01: The Android client MUST use the native Android soft keyboard
through a focused text-entry control.

FR-KEY-02: Text submitted from the mobile input control MUST be
delivered to the host and inserted at the computer's current focused
input target.

FR-KEY-03: The client MUST provide dedicated controls for Enter,
Backspace, Tab, Escape, Delete, arrows, and common modifier keys.

FR-KEY-04: Common shortcuts (Ctrl+C, Ctrl+V, Ctrl+A, Ctrl+Z, Alt+Tab,
etc.) SHOULD be available through a shortcut panel.

FR-KEY-05: The implementation MUST distinguish text input from key
events. Unicode text must not be simulated as a sequence of US-layout
key presses.

FR-KEY-06: The host MUST release any held modifier/button state when a
session disconnects or times out.

FR-KEY-07: The UI MUST explain that some secure fields, elevated
applications, games, or OS login screens may restrict synthetic input.

## 6.3 Keyboard interaction design

The mobile keyboard should remain the operating system's native
keyboard, not a custom keyboard implementation. A dedicated text-entry
area in DEXILE should receive text from the native IME and send
committed text to the host. The app should provide a separate compact
toolbar for special keys and shortcuts. The user must be able to dismiss
the keyboard and return to the touchpad without losing the paired
session.

## 6.4 Clipboard

FR-CLIP-01: The mobile client MUST retain access to the phone's normal
native clipboard through the standard Android copy/paste interaction.
DEXILE must not replace or disable the system clipboard.

FR-CLIP-02: The mobile UI MUST include a clearly visible action such as
'Get PC Clipboard'.

FR-CLIP-03: When the user taps 'Get PC Clipboard', the host MUST read
the current computer clipboard and return supported content to the
mobile client.

FR-CLIP-04: The mobile app MUST display the retrieved PC clipboard
content in a readable preview with a Copy to phone clipboard action.

FR-CLIP-05: When the user chooses 'Copy to phone clipboard', DEXILE MUST
write the retrieved content to the Android clipboard using the supported
platform API.

FR-CLIP-06: The client SHOULD provide 'Send phone clipboard to PC'. It
must read the phone clipboard only after an explicit user action or a
permitted foreground interaction.

FR-CLIP-07: Clipboard synchronisation MUST be user-controlled. No silent
continuous clipboard polling or upload is permitted by default.

FR-CLIP-08: Initial clipboard support MUST include plain text. Image and
rich-format clipboard support MAY be added later and must be
capability-negotiated.

FR-CLIP-09: The UI MUST show source, last retrieval time, and transfer
status where useful. Clipboard contents must not be written to
diagnostic logs.

Platform constraint: Android versions restrict background clipboard
access. DEXILE must not promise unrestricted background clipboard
monitoring. The initial design uses explicit foreground actions, which
are more predictable and privacy-preserving. The host can read its
clipboard when a user-authorised request arrives, subject to OS
permissions and session policy.

## 6.5 File transfer

FR-FILE-01: The mobile client MUST allow the user to select one or more
files using the Android system document picker.

FR-FILE-02: The PC host MUST allow the user to choose or configure an
approved receive directory.

FR-FILE-03: The mobile client MUST display files offered by the host and
allow the user to select files for download.

FR-FILE-04: Both directions MUST display file name, size, progress,
completion, failure, and cancellation state.

FR-FILE-05: The host MUST prevent path traversal and must not accept
arbitrary destination paths from a remote client.

FR-FILE-06: Existing destination files MUST not be silently overwritten.
Provide a clear conflict policy (rename, replace after confirmation, or
cancel).

FR-FILE-07: Transfers SHOULD stream data rather than loading entire
files into memory.

FR-FILE-08: The implementation SHOULD support cancellation and clean up
incomplete temporary files.

FR-FILE-09: The initial release MAY impose a configurable maximum file
size and must show the limit before transfer.

## 6.6 Device discovery and pairing

FR-CONN-01: The Android app SHOULD discover available DEXILE hosts on
the same local network using mDNS/DNS-SD.

FR-CONN-02: If discovery fails, the user MUST be able to enter the host
IP address and port manually.

FR-CONN-03: Pairing MUST require a user-visible approval step on the
host or a secure one-time pairing confirmation.

FR-CONN-04: QR pairing MAY encode a short-lived pairing token and host
endpoint. It MUST NOT contain a permanent reusable secret.

FR-CONN-05: The host MUST persist paired-device identity and allow the
user to revoke it.

FR-CONN-06: The app SHOULD remember trusted hosts and offer one-tap
reconnect after successful pairing.

FR-CONN-07: Reconnection MUST re-authenticate and establish a new
session; it must not reuse expired session tokens.

FR-CONN-08: The host MUST show a visible indicator when a remote client
is connected.

## 6.7 Additional controls

FR-EXTRA-01: Provide a presentation mode with next/previous slide,
pointer, and blank-screen shortcut where supported.

FR-EXTRA-02: Provide media controls for play/pause, next/previous, and
volume where supported by the host OS.

FR-EXTRA-03: Provide a host status view showing host name, OS, network
address, connection state, and client identity.

FR-EXTRA-04: Remote lock or shutdown MAY be added only with explicit
confirmation and clear host-side policy. It is not required for the
first release.

# 7. Connection and Pairing Workflow

## 7.1 First-time setup

User installs and launches DEXILE Host on the computer.

Host starts in a safe, non-public local-network mode and displays its
pairing screen.

User installs and opens the Android APK.

The app searches for hosts on the same network and lists discovered
computers by host name and operating system.

User selects a host. If discovery is unavailable, the user can enter the
host address manually.

The host displays a short-lived QR code or pairing approval prompt.

The mobile app scans or confirms the pairing request. Both sides verify
the pairing transaction.

The host stores the paired-device identity and issues a scoped
credential.

The client opens a session and receives the host's supported feature
capabilities.

## 7.2 Reconnection

After a successful pairing, the app should list the trusted host. A
reconnect attempt should be available without repeating QR pairing, but
it must authenticate using a stored device credential. The app must
provide a clear 'Forget device' action. If the host identity changes
unexpectedly, the client must ask the user to verify the host rather
than silently trusting it.

## 7.3 Network assumptions

The first release targets devices on the same Wi-Fi or personal hotspot.
The host must bind only to the required local interfaces by default and
must not expose an unauthenticated service to the public internet.
Client and host must handle firewall prompts with clear setup guidance.
Network isolation on some guest Wi-Fi networks may prevent discovery;
manual IP entry is the fallback.

# 8. Clipboard Behaviour and Constraints

| Action \| User action \| Expected result \|

| --- \| --- \| --- \|

| Use phone clipboard \| Use normal Android copy/paste or the keyboard
  clipboard UI. \| Android system clipboard remains available as usual.
  \|

| Get PC clipboard \| Tap the dedicated DEXILE button. \| Host reads
  current clipboard and sends supported text to the app preview. \|

| Copy retrieved text to phone \| Tap 'Copy to phone clipboard'. \| Text
  is written to Android clipboard; user can paste it in any app. \|

| Send phone clipboard to PC \| Tap 'Send phone clipboard to PC'. \| App
  reads clipboard in the foreground and asks host to set its clipboard.
  \|

| Clipboard unavailable \| Host OS/API cannot access clipboard or
  session is not authorised. \| Show a specific error; do not report
  success. \|

Do not implement clipboard polling as the default. Avoid storing
clipboard content in logs, analytics, crash reports, or persistent
history unless a future feature explicitly opts in and documents
retention. Clipboard preview should be cleared when the user chooses
Clear or when the session ends, unless the user explicitly copies it to
the phone clipboard.

# 9. File Transfer Requirements

## 9.1 User experience

The transfer screen must distinguish Send to PC and Receive from PC.

Show selected file names, sizes, destination, progress percentage,
transfer speed where available, and final status.

Allow cancellation while a transfer is in progress.

Use a clear confirmation for overwrite or potentially large transfers.

Use temporary files and atomically move completed files into the
selected destination where the platform permits.

## 9.2 Safety

Never execute transferred files automatically.

Do not scan or index the user's entire disk. Only expose files
explicitly selected or placed in a user-approved shared area.

Validate file metadata and destination paths on the host.

Use authenticated transfer requests and enforce per-session permissions.

Do not trust file names, MIME types, or sizes supplied by the remote
client without validation.

# 10. Security and Privacy Requirements

SEC-01: All paired-session traffic MUST be authenticated. Use TLS for
TCP-based communication, including local-network connections, with a
safe certificate/pairing trust model.

SEC-02: Pairing tokens MUST be random, short-lived, single-use, and
invalidated after pairing or expiry.

SEC-03: Session credentials MUST be scoped, revocable, and stored using
platform-protected storage where available.

SEC-04: The host MUST reject unauthenticated input, clipboard, and
file-transfer requests.

SEC-05: The host MUST validate all message schemas, numeric ranges, file
paths, sizes, and operation permissions.

SEC-06: The host MUST provide a visible connected-client indicator and a
one-action disconnect/revoke control.

SEC-07: DEXILE MUST NOT collect telemetry or upload clipboard/file
contents to a central service.

SEC-08: Logs MUST exclude passwords, tokens, clipboard payloads, and
file contents. Diagnostic logs should be opt-in or sanitised.

SEC-09: The default host configuration MUST be local-network only.
Internet exposure must not be enabled by default.

SEC-10: The host MUST release held mouse buttons and modifier keys on
disconnect, timeout, or application shutdown.

SEC-11: Destructive or system-level operations, if added later, MUST
require explicit user confirmation and be disabled by default.

# 11. UX and Accessibility Requirements

The first screen should show discovered devices and a clear manual
connection option.

The connected screen should provide obvious tabs or modes for Touchpad,
Keyboard, Clipboard, and Files.

Connection state must remain visible across screens.

Touchpad controls must use sufficiently large touch targets and support
portrait and landscape layouts.

Provide adjustable pointer sensitivity and scroll sensitivity.

Do not hide essential controls behind gestures alone; provide visible
alternatives.

Use consistent labels such as 'Get PC Clipboard', 'Send Phone
Clipboard', 'Send to PC', and 'Receive from PC'.

Display actionable errors, for example firewall blocked, host
unavailable, pairing expired, permission denied, or transfer
interrupted.

Support dark and light themes and respect system theme where practical.

Do not use excessive animations or decorative UI that affects input
responsiveness.

# 12. Non-Functional Requirements

| ID \| Requirement \|

| --- \| --- \|

| NFR-PERF-01 \| Pointer movement should feel responsive on a normal
  local Wi-Fi network. Establish and measure a latency target during
  testing; do not claim a guaranteed latency independent of network
  conditions. \|

| NFR-PERF-02 \| Interactive events must use a persistent connection and
  avoid per-event HTTP request overhead. \|

| NFR-PERF-03 \| File transfer must stream data and remain usable for
  large files within the configured limit. \|

| NFR-REL-01 \| Unexpected disconnects must return the UI to a safe
  state and release held input state. \|

| NFR-REL-02 \| A failed transfer must not leave a partially written
  file presented as complete. \|

| NFR-COMP-01 \| Protocol versioning and capability negotiation must
  permit clients and hosts to reject incompatible versions gracefully.
  \|

| NFR-MAINT-01 \| OS-specific behaviour must be isolated behind adapters
  and covered by platform tests. \|

| NFR-ACCESS-01 \| Core touch targets and text must be usable on common
  phone screen sizes and desktop browsers. \|

| NFR-PRIV-01 \| No account or cloud service should be required for
  local-network operation. \|

| NFR-OBS-01 \| Provide structured, sanitised logs with configurable
  verbosity. \|

# 13. Repository and Engineering Requirements

## 13.1 Repository layout

Use a monorepo so the protocol, host, Android client, and web client can
evolve together. The exact folder names may be adjusted during
implementation, but the separation of responsibilities must remain.

dexile/ ├── README.md ├── LICENSE ├── CONTRIBUTING.md ├── SECURITY.md
├── CODE_OF_CONDUCT.md ├── AGENTS.md ├── docs/ │ ├── requirements/ │ │
└── SRS.md │ ├── architecture/ │ │ ├── overview.md │ │ ├── protocol.md │
│ ├── security.md │ │ └── platform-support.md │ ├── setup/ │ └──
decisions/ ├── protocol/ │ ├── schemas/ │ └── examples/ ├── host/ │ ├──
core/ │ ├── platform/ │ │ ├── windows/ │ │ ├── linux/ │ │ └── macos/ │
└── packaging/ ├── android/ │ ├── app/ │ └── tests/ ├── web/ │ ├── src/
│ └── tests/ ├── scripts/ ├── tests/ │ ├── integration/ │ └──
compatibility/ └── .github/ └── workflows/

## 13.2 Required documentation

README.md: product overview, screenshots, feature list, supported
platforms, quick-start and release links.

AGENTS.md: authoritative instructions for AI coding agents, architecture
boundaries, commands, test expectations, and prohibited shortcuts.

docs/architecture/overview.md: component responsibilities, data flow,
and deployment topology.

docs/architecture/protocol.md: message types, schemas, authentication,
errors, version negotiation, and examples.

docs/architecture/security.md: threat model, trust boundaries, secrets,
clipboard and file-transfer risks.

Platform setup documents: prerequisites, permissions, firewall guidance,
build/run and troubleshooting.

CONTRIBUTING.md: branch, commit, pull request, coding, and testing
conventions.

## 13.3 Code quality

Use formatting, linting, static analysis, and automated tests for each
language.

Do not commit generated build outputs, local secrets, signing keys,
machine-specific paths, or user data.

Use environment variables or local ignored configuration for
development-only settings.

Keep dependencies minimal and pinned or locked using each ecosystem's
standard lockfile.

Document why a dependency is needed, especially for input injection,
clipboard access, networking, and discovery.

Use meaningful error types and avoid swallowing exceptions.

Add tests for protocol validation and security-sensitive code before
adding UI polish.

# 14. Build, Release and Installation

## 14.1 GitHub Actions

Pull requests MUST run formatting, lint, unit tests, protocol/schema
checks, and relevant build checks.

Tagged releases MUST trigger platform build jobs.

Release workflow MUST build the Android APK, Windows installer/package,
and web production bundle.

Linux and macOS artifacts should be added when those host adapters are
supported and tested.

Artifacts MUST be attached to a GitHub Release with version, platform,
architecture, and checksum information.

Use repository secrets only for signing credentials. Never commit
signing keys or passwords.

A release must not be marked stable if its required platform build or
test job fails.

## 14.2 User installation flow

The GitHub Releases page should clearly group downloads by platform and
architecture.

Each artifact should have a short installation instruction and supported
OS range.

The Windows installer should install the host and provide Start Menu and
optional startup controls.

The host should be launchable without opening a terminal.

Developer mode must remain available through documented commands.

First launch should show pairing instructions and local firewall
guidance.

## 14.3 Clone and run

A developer must be able to clone the repository and run each component
using documented commands. Provide a root-level development guide with
prerequisites and commands for host, Android, and web. Where possible,
provide scripts or task-runner commands that validate prerequisites and
produce clear errors. Do not require a user to install every platform
toolchain when they only intend to run one component.

# 15. Testing and Acceptance Criteria

## 15.1 Required test categories

| Category \| Coverage \|

| --- \| --- \|

| Unit \| Protocol validation, coordinate scaling, gesture mapping,
  pairing-token lifecycle, file-path validation, clipboard conversion.
  \|

| Integration \| Client-host session, authentication, reconnect,
  clipboard request/response, file upload/download. \|

| Platform \| Windows input and clipboard adapter; later Linux and macOS
  adapters. \|

| UI \| Pairing, connection state, touchpad, keyboard, clipboard,
  transfer progress, errors. \|

| Security \| Unauthenticated request rejection, expired token
  rejection, path traversal, oversized payloads, malformed messages. \|

| Network \| Host unavailable, Wi-Fi change, discovery failure, latency,
  packet loss, reconnect and timeout. \|

| Release \| Install, launch, upgrade, uninstall, artifact naming and
  checksums. \|

## 15.2 MVP acceptance criteria

A user can install and launch the Windows host without manually running
source commands.

An Android user can discover or manually enter the Windows host and
complete authenticated pairing.

The mobile touchpad can move the Windows pointer and perform left-click,
right-click, double-click, drag, and scroll.

The mobile native keyboard can send ordinary text and the supported
special keys to the Windows host.

Tapping 'Get PC Clipboard' retrieves supported plain text from the
Windows clipboard and displays it on the phone.

The user can copy the retrieved PC clipboard text into the Android
clipboard.

The user can explicitly send phone clipboard text to the PC.

The user can transfer a selected file from phone to PC and a selected PC
file to phone, with progress and cancellation.

Disconnecting releases held keys/buttons and stops accepting session
actions.

An unpaired or unauthenticated device cannot control the host or read
its clipboard.

The repository contains documented clone/run instructions and CI builds
the Android APK and Windows artifact.

## 15.3 Definition of done for each feature

A feature is complete only when its UI state, protocol contract, host
implementation, permission/error handling, automated tests, user
documentation, and relevant platform verification are present. A working
happy-path demo alone is not sufficient.

# 16. Delivery Phases

| Phase \| Scope \| Exit condition \|

| --- \| --- \| --- \|

| 0 --- Foundation \| Repository, architecture, protocol schemas, host
  skeleton, Android/web skeleton, CI checks. \| All components build;
  protocol and security boundaries documented. \|

| 1 --- Pairing \| Windows host, Android discovery/manual connect,
  QR/approval pairing, authenticated session. \| Pair and reconnect
  reliably on local Wi-Fi/hotspot. \|

| 2 --- Mouse \| Pointer movement, click, double-click, right-click,
  scroll, drag, sensitivity. \| All mouse acceptance tests pass on
  Windows. \|

| 3 --- Keyboard \| Native Android IME text input, special keys,
  modifier shortcuts. \| Text and supported key events work with correct
  focus and disconnect handling. \|

| 4 --- Clipboard \| Get PC Clipboard, preview, copy to phone, send
  phone clipboard to PC. \| Explicit two-way plain-text clipboard
  actions pass tests. \|

| 5 --- Files \| Two-way file transfer, progress, cancellation, conflict
  handling. \| Transfers work without unsafe path access or
  incomplete-file confusion. \|

| 6 --- Release quality \| Windows installer, APK release, web client,
  documentation, security review. \| Public beta artifacts and setup
  instructions are available. \|

| 7 --- Other desktop OS \| Linux/macOS adapters and packaging. \| Each
  platform passes its own compatibility and security tests. \|

# 17. Agentic IDE Implementation Instructions

The following instructions are mandatory for any AI coding agent working
in this repository.

Read README.md, AGENTS.md, the SRS, architecture documents, protocol
schemas, and relevant existing source files before making changes.

Inspect the current repository state before proposing or applying edits.
Preserve working code and existing conventions unless a change is
required and justified.

Do not replace the architecture, framework, database, protocol, or build
system without documenting the reason and obtaining maintainer approval.

Implement in the delivery phases defined in this document. Do not start
later-phase features while earlier acceptance criteria remain unmet
unless explicitly instructed.

Before coding a feature, identify affected modules, protocol messages,
platform adapters, tests, documentation, and migration/compatibility
impact.

Do not create placeholder implementations that report success without
performing the real operation. If a platform capability is unavailable,
return a precise unsupported-capability response.

Do not use browser APIs as a substitute for host OS input or clipboard
access. Browser limitations must be respected and host operations must
be requested through the authenticated protocol.

Do not use global clipboard polling or silently capture clipboard
contents.

Do not expose the host to the public internet or disable authentication
to simplify development.

Do not add arbitrary remote command execution, shell access, or hidden
persistence.

Use typed protocol messages and validate every inbound request at the
host boundary.

Keep Windows-specific code in the Windows adapter. Do not embed
Windows-only assumptions in shared core modules.

For every code change, add or update tests and run the relevant
formatter, linter, unit tests, and build commands.

When a command cannot be run due to missing tools or platform access,
report the exact command and limitation; do not claim it passed.

Update documentation and protocol schemas in the same change as
behaviour changes.

For ambiguous requirements or conflicting existing implementations, stop
and report the conflict with options rather than silently choosing a
destructive rewrite.

Keep changes small, reviewable, and grouped by feature. Do not mix
unrelated refactors into feature work.

Never commit secrets, tokens, private certificates, clipboard contents,
or user files.

## 17.1 Expected implementation workflow

Summarise the existing implementation and identify relevant files.

Map the requested task to SRS requirement IDs and acceptance criteria.

Propose a short implementation plan and list any assumptions or risks.

Implement the smallest complete vertical slice.

Add tests for success, failure, malformed input, and
disconnect/permission cases.

Run checks and report actual results.

Update relevant docs and provide a concise change summary.

## 17.2 Required task completion report

Every agentic task should finish with: (1) files changed, (2)
requirements addressed, (3) design decisions, (4) commands executed and
their results, (5) tests not run and why, (6) known limitations, and (7)
suggested next task. Do not claim a feature is complete when acceptance
criteria remain unverified.

# 18. Risks, Constraints and Decisions

| Area \| Risk or constraint \| Required response \|

| --- \| --- \| --- \|

| Android clipboard \| OS versions limit background clipboard reads. \|
  Use explicit foreground actions; do not promise unrestricted
  background sync. \|

| Desktop input \| Synthetic input permissions and APIs differ by OS. \|
  Implement per-OS adapters and report unsupported capabilities. \|

| Browser client \| Browsers cannot directly inject OS input or freely
  read/write clipboard. \| Use browser permissions and authenticated
  host requests; show limitations clearly. \|

| Local discovery \| Guest Wi-Fi or firewall may block mDNS. \| Provide
  manual IP/port fallback and troubleshooting guidance. \|

| TLS on LAN \| Self-signed certificates can create trust UX complexity.
  \| Design a pairing-based trust process; do not disable encryption as
  a shortcut. \|

| Cross-platform packaging \| Installers and signing differ by OS. \|
  Release only tested artifacts and document platform-specific
  installation. \|

| Unicode input \| Keyboard layouts and IME composition differ. \| Use
  text messages for committed Unicode text and separate key events for
  shortcuts. \|

| File permissions \| Host and mobile file access are permission-scoped.
  \| Use system pickers and explicit receive directories. \|

## 18.1 Decisions fixed for the initial implementation

Android is the first mobile platform.

Windows is the first fully implemented desktop host.

Linux and macOS are planned compatibility targets and must be
accommodated by the architecture.

A browser-based client is maintained as a separate client using the
shared protocol.

Local Wi-Fi and personal hotspot are the initial connectivity scope.

Mouse, native mobile keyboard input, explicit clipboard
retrieval/sharing, and two-way file transfer are core features.

GitHub is the source repository and release distribution channel.

The product does not require a cloud account or central server for
local-network operation.

# Appendix A --- Suggested Protocol Message Families

This appendix describes message families, not a final wire schema. The
exact JSON/CBOR representation and field definitions must be specified
in docs/architecture/protocol.md before implementation.

| Family \| Example message names \| Purpose \|

| --- \| --- \| --- \|

| Session \| hello, capabilities, session.start, session.close,
  heartbeat \| Negotiate versions and maintain a live session. \|

| Input \| pointer.move, pointer.button, pointer.scroll, keyboard.text,
  keyboard.key \| Control pointer and keyboard. \|

| Clipboard \| clipboard.get_host, clipboard.host_result,
  clipboard.set_host, clipboard.status \| Explicit clipboard retrieval
  and transfer. \|

| Transfer \| transfer.offer, transfer.accept, transfer.chunk,
  transfer.progress, transfer.cancel, transfer.complete \| Transfer
  files with validation and progress. \|

| Pairing \| pairing.begin, pairing.challenge, pairing.approve,
  pairing.complete, pairing.revoke \| Establish and revoke trust. \|

| Errors \| error \| Return stable error codes and human-readable
  messages. \|

# Appendix B --- Required Host Capability Flags

The host should send a capability object after authentication. Clients
must enable or disable UI controls based on actual capabilities rather
than assuming every platform supports every operation.

input.pointer_move, input.pointer_buttons, input.scroll, input.text,
input.special_keys

clipboard.read_text, clipboard.write_text

files.upload, files.download, files.cancel

presentation.controls, media.controls

host.os, host.version, protocol.version

# Appendix C --- Glossary

| Term \| Meaning \|

| --- \| --- \|

| Host \| The computer running DEXILE Host and performing OS-level
  operations. \|

| Client \| The Android or browser application controlling the host. \|

| Pairing \| The user-approved process that establishes trust between a
  client and host. \|

| Session \| An authenticated, active client-host connection. \|

| IME \| Input Method Editor; the Android system component that provides
  the native on-screen keyboard. \|

| mDNS/DNS-SD \| Local-network service discovery mechanism. \|

| Capability negotiation \| The host's declaration of which features are
  available on its OS and build. \|

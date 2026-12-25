# Architecture Overview

DEXILE has one host process per computer. Clients ask it to act; only the host touches the operating system.

```text
Android app ──┐                    ┌── InputAdapter ─────┐
              ├─ TLS ─ host core ──┤                     ├─ Windows, later Linux and macOS
Web client ───┘            │       └── ClipboardAdapter ─┘
                           └── host window and tray (in-process)
```

| Part | Location | Responsibility |
| --- | --- | --- |
| Protocol | `protocol/` | Schemas, shared examples and test vectors |
| Host core | `host/core/` | Network server, pairing, sessions, validation, transfers, settings |
| Platform interfaces | `host/platform/api/` | Input, clipboard and secret-storage traits; capability reporting |
| Platform code | `host/platform/<os>/` | The only place for OS-specific calls |
| Host app | `host/app/` | Window, tray, QR code, approvals |
| Android app | `android/` | Touchpad, keyboard, clipboard, files, discovery |
| Web client | `web/` | The same functions within browser limits |

Today `protocol/`, `host/core/` and `host/platform/api/` exist, with minimal Android and web apps. They read and check
protocol messages but cannot connect. OS adapters and the host app come in later phases.

## Rules

- Core never depends on the host window or on a specific operating system.
- Every inbound message goes through size, schema, session, permission and capability checks, in that order, before
  reaching an adapter.
- Interactive messages use the WebSocket. File content uses HTTPS so that it cannot delay input.
- Missing platform support returns `unsupported_capability`, never false success.

See [protocol.md](protocol.md), [security.md](security.md) and [platform-support.md](platform-support.md).

# Decisions

Changing one of these needs maintainer approval and an update here.

| # | Decision | Reason | Main cost |
| --- | --- | --- | --- |
| 1 | Replace the Node.js prototype with a Rust host, Kotlin app and TypeScript web client | Required by SRS 5.1; the prototype lacked enforced authentication, encryption and path checks | Nothing usable until Phase 1 |
| 2 | Tauri 2 for the host window, with core independent of it | Tray, window and Windows installer in one lightweight tool | Needs WebView2 |
| 3 | JSON messages defined by JSON Schema | One set of examples tests three languages | Larger than a binary format, acceptable for these messages |
| 4 | File content over HTTPS, not WebSocket chunks | SRS 5.1; large files cannot delay input. Replaces the suggested `transfer.chunk` | Needs transfer tickets |
| 5 | Device key pairs, not shared secrets | Nothing reusable is stored on the host or sent | Different key APIs per client |
| 6 | Pin the host key; pair by QR or six-digit comparison | Safe on a LAN without a certificate authority | Browsers cannot pin |
| 7 | ZXing for QR scanning | Avoids the usage metrics sent by ML Kit | Slightly weaker scanning in poor light |
| 8 | Defaults: port 47823, 2 GiB file limit, Android API 26, one active controller | The SRS leaves these open | Port, file limit and session policy are configurable |
| 9 | Web client checks messages with `@cfworker/json-schema` | Uses the shared schemas directly and works under a strict content security policy, unlike validators that generate code | One runtime dependency |
| 10 | Optional **Open to connect** setting, off by default | Requested by the maintainer: phones on a trusted network can connect without approval on the host | Anyone on that network can take control while it is on |

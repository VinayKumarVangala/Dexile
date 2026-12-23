# Development Guide

Install only what the component you are working on needs.

| Component | Prerequisites | Status |
| --- | --- | --- |
| Protocol | Node.js 22 or later | Available |
| Host | Rust stable; on Windows, Visual Studio Build Tools with the "Desktop development with C++" workload | Not created yet |
| Android | JDK 17 or later and the Android SDK | Not created yet |
| Web | Node.js 22 or later | Not created yet |

## Protocol checks

```powershell
npm ci --prefix protocol
npm test --prefix protocol
```

These validate every example in both directions, confirm that each message has an example and is documented, and
verify the cryptographic test vectors.

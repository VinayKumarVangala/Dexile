# Development Guide

Install only what the component you are working on needs. Run commands from the repository root.

| Component | Prerequisites |
| --- | --- |
| Protocol | Node.js 22 or later |
| Host | Rust stable; on Windows also Visual Studio Build Tools with the C++ compiler and a Windows SDK |
| Web | Node.js 22 or later |
| Android | JDK 17 or later and the Android SDK with platform 37 |

## Protocol

```powershell
npm ci --prefix protocol
npm test --prefix protocol
```

Checks every shared example, the cryptographic test vectors, and that every message is documented.

## Host

```powershell
cargo fmt --all --check --manifest-path host/Cargo.toml
cargo clippy --manifest-path host/Cargo.toml --workspace --all-targets --all-features -- -D warnings
cargo test --manifest-path host/Cargo.toml --workspace --all-features
```

On Windows, run the host with:

```powershell
cargo run --manifest-path host/Cargo.toml -p dexile-host
```

Set `DEXILE_LOG=debug` for more detail. Logs never contain typed text, clipboard content or file names. Settings, paired
devices and the encrypted identity key are in `%LOCALAPPDATA%\dev.dexile.host`.

## Web

```powershell
npm ci --prefix web
npm run dev --prefix web
```

Checks: `format:check`, `lint`, `test` and `build`, each run with `npm run <name> --prefix web`.

## Android

Open the `android` folder in Android Studio, or set the SDK location in `android/local.properties`
(`sdk.dir=C\:/Users/you/AppData/Local/Android/Sdk`) and run:

```powershell
android\gradlew.bat -p android spotlessCheck :protocol:test :app:lintDebug :app:assembleDebug
```

The debug APK is written to `android/app/build/outputs/apk/debug/`. `spotlessApply` fixes formatting.
`:app:testDebugUnitTest` tests the touchpad gestures. To install on a phone with USB debugging, use `:app:installDebug`.

## Installing on Windows

This builds an installer for the current user and needs no administrator rights:

```powershell
cd host/app
npx @tauri-apps/cli@2.13.1 build
```

The installer is in `host/target/release/bundle/nsis`. It is not signed yet, so Windows may warn before running it. Quit
a running DEXILE from the tray first.

## Connecting

1. Connect the phone and computer to the same Wi-Fi or hotspot.
2. If Windows marks that network as public, choose **Allow on this network** in DEXILE Host. Do this only on a network
   you trust.
3. If Windows Firewall asks, allow DEXILE Host. If you refused before, change it in Windows Security under
   **Allow an app through firewall**.
4. Choose **Show pairing code** in DEXILE Host and scan it with the phone.

If the phone cannot connect, guest Wi-Fi may be keeping devices apart. Use a hotspot instead.

## Releasing

Pushing a tag such as `v0.1.0` builds both apps, signs the APK and publishes a preview with checksums. First set the same
version in `host/Cargo.toml` and `android/app/build.gradle.kts`, raise `versionCode`, and write
`docs/releases/<tag>.md`.

The workflow needs two repository secrets: `ANDROID_KEYSTORE`, the keystore in Base64, and `ANDROID_KEYSTORE_PASSWORD`.
The key must have the alias `dexile`. Only the maintainer holds it. Back it up outside Git, because updates signed with
another key cannot be installed over the app.

## Moving download caches

Rust and Gradle keep downloads in your user folder. To use another drive, set `CARGO_HOME` and `GRADLE_USER_HOME`,
then restart your terminal and editor.

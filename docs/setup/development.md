# Development Guide

Install only what the component you are working on needs. Run commands from the repository root.

| Component | Prerequisites |
| --- | --- |
| Protocol | Node.js 22 or later |
| Host | Rust stable; on Windows also Visual Studio Build Tools with the C++ compiler and a Windows SDK |
| Web | Node.js 22 or later |
| Android | JDK 17 or later and the Android SDK with platform 37 |

Nothing connects yet. These skeletons read and check protocol messages; networking starts in Phase 1.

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

There is no program to run yet, only libraries.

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

## Moving download caches

Rust and Gradle keep downloads in your user folder. To use another drive, set `CARGO_HOME` and `GRADLE_USER_HOME`,
then restart your terminal and editor.

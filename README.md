# nsh-wake-lock

Keep the screen or the machine awake while the app needs it, and release it reliably, for [Native Shell](https://nsh.dev) apps in Rust and in TSX. Behavior mirrors [`wakelock_plus`](https://pub.dev/packages/wakelock_plus), [`expo-keep-awake`](https://docs.expo.dev/versions/latest/sdk/keepawake/) and [`keepawake-rs`](https://github.com/rustdesk-org/keepawake-rs).

What it does:

- Holds display, idle, or system-sleep wake locks on desktop, display locks on iOS and Android, and screen wake locks on the web.
- Releases Rust guards on explicit release, on drop, or on panic unwind. TSX has no deterministic destructor, so a TSX guard releases when `release()` is called, exactly once.
- Reports failures with stable error codes such as `ERR_WAKE_LOCK_NOT_ACQUIRED` or `ERR_WAKE_LOCK_BACKGROUNDED`.
- Exposes `#[native_module("nsh-wake-lock/native")]` with `WakeLock`, `rustBackend`, `webBackend`, `memoryBackend`, and `expo-keep-awake` / `wakelock_plus` tag helpers in TSX. The tag helpers default to `webBackend()`; on native targets, call `setTagBackend(rustBackend())` before the first tag call.

`docs/parity.md` lists every reference API and what it does here. `docs/decisions.md` says why each choice was made.

## Install

In the app's directory:

```sh
nsh add nsh-wake-lock
```

Needs NSH 0.11.1 or later.

The TSX imports are `nsh-wake-lock`, `nsh-wake-lock/rust` and `nsh-wake-lock/memory`.

## Try the demo

The demo in `examples/demo` acquires and releases a display lock through `rustBackend()`. Open it on the web at https://supernsh.github.io/wake-lock/, or download a build of the latest `master`:

| Platform | Download |
|---|---|
| macOS (Apple silicon) | [wake-lock-demo-macos-arm64.zip](https://github.com/SuperNSH/wake-lock/releases/latest/download/wake-lock-demo-macos-arm64.zip) |
| macOS (Intel) | [wake-lock-demo-macos-x86_64.zip](https://github.com/SuperNSH/wake-lock/releases/latest/download/wake-lock-demo-macos-x86_64.zip) |
| Linux x86_64 | [wake-lock-demo-linux-x86_64.tar.gz](https://github.com/SuperNSH/wake-lock/releases/latest/download/wake-lock-demo-linux-x86_64.tar.gz) |
| Linux arm64 | [wake-lock-demo-linux-arm64.tar.gz](https://github.com/SuperNSH/wake-lock/releases/latest/download/wake-lock-demo-linux-arm64.tar.gz) |
| Windows x86_64 | [wake-lock-demo-windows-x86_64.zip](https://github.com/SuperNSH/wake-lock/releases/latest/download/wake-lock-demo-windows-x86_64.zip) |
| Windows arm64 | [wake-lock-demo-windows-arm64.zip](https://github.com/SuperNSH/wake-lock/releases/latest/download/wake-lock-demo-windows-arm64.zip) |
| iOS simulator | [wake-lock-demo-ios-simulator.zip](https://github.com/SuperNSH/wake-lock/releases/latest/download/wake-lock-demo-ios-simulator.zip) |
| Android (arm64) | [wake-lock-demo-android.apk](https://github.com/SuperNSH/wake-lock/releases/latest/download/wake-lock-demo-android.apk) |
| Web (static site) | [wake-lock-demo-web.tar.gz](https://github.com/SuperNSH/wake-lock/releases/latest/download/wake-lock-demo-web.tar.gz) |

- **macOS:** the app is signed ad hoc, not notarized, and needs macOS 14 or later. Clear the browser quarantine before opening it: `xattr -dr com.apple.quarantine <the unzipped .app>`.
- **iOS simulator:** an arm64 simulator build, so it needs Xcode with an iOS simulator runtime on an Apple silicon Mac. Unzip and install it on a booted simulator with `xcrun simctl install booted <the unzipped .app>`, or drag the `.app` onto the simulator window.

## Install and use it in Rust

Add the crate to `Cargo.toml`:

```toml
[dependencies]
nsh-wake-lock = "0.6"
```

```rust
use nsh_wake_lock::{WakeLock, WakeLockError, WakeLockOptions};

async fn hold_display(lock: &WakeLock) -> Result<(), WakeLockError> {
    let mut options = WakeLockOptions::default();
    options.display = true;
    options.reason = Some("Playing video".to_owned());
    let guard = lock.acquire(&options).await?;
    // Released automatically on drop, or explicitly with guard.release().
    guard.release()
}
```

## Install and use it in TSX

After `nsh add nsh-wake-lock`, import as below. From a local checkout instead, add a path dependency in the app's `nsh.json`:

```json
{
  "name": "My app",
  "id": "com.example.app",
  "version": "0.1.0",
  "build": 1,
  "entry": "App.tsx",
  "dependencies": {
    "nsh-wake-lock": { "path": "path/to/wake-lock" }
  }
}
```

```tsx
import { WakeLock } from "nsh-wake-lock";
import { rustBackend } from "nsh-wake-lock/rust";

const lock = new WakeLock(rustBackend());
const guard = await lock.acquire({ display: true, reason: "Playing video" });
guard.release();
```

`examples/demo` is a complete app that acquires and releases a display lock through `rustBackend()`. `examples/tsx-app` holds the TSX example and `nsh test` suite, and `examples/rust-app` holds the Rust example and headless test.

## Layout

- `src/`: the Rust crate and native module — API in `lib.rs`, `options.rs`, `error.rs`, `backend.rs`, `lock.rs`, `fake.rs`, `native.rs`, and platform bridges under `src/platform/`.
- `tsx/`: the TypeScript module (`index.ts`, `lock.ts`, `errors.ts`, `options.ts`, `backend.ts`, `tags.ts`, `web.ts`, `rust.ts`, `memory.ts`).
- `tests/`: Rust integration tests (`lock.rs`, `errors.rs`, `edge_cases.rs`).
- `examples/demo/`: NSH demo app packaged for all nine targets.
- `examples/tsx-app/`: TSX example and pure `nsh test` suite.
- `examples/rust-app/`: Rust example and `nsh_testing::Headless` test.
- `docs/`: `brief.md`, `goals.md`, `decisions.md`, `parity.md`.

## What CI does, and what it does not

CI runs on every push to `master` and on pull requests:

- **Format**: `cargo fmt --all -- --check` for the root crate and `examples/rust-app`.
- **Rust** on Linux, macOS and Windows: Clippy with `-D warnings` over all targets and the test suite for `nsh-wake-lock` and `examples/rust-app`.
- **Package**: `scripts/publish-crates.sh verify` and `scripts/check-nsh-add.sh`, which installs the packaged `.crate` into a fresh TSX app with `nsh add --path` and checks all three exports.
- **Cross-check** for iOS, the iOS simulator, Android and wasm: Clippy for each target, which compiles each platform's code. The two iOS targets run in the macOS leg of the Rust job.
- **TypeScript**: `nsh check`, `nsh build` with no warnings, and `nsh test` in `examples/tsx-app`, plus `nsh check` in `examples/demo`.
- **Demo**, on `master` only (or manual dispatch with `demo: true`): NSH 0.11.1 is installed with its official installer, `examples/demo` is packaged for macOS, Linux and Windows (x86_64 and arm64), the iOS simulator, Android and web, and the `latest` release is replaced with those nine builds.
- **Pages**, on `master` only: the demo's web build is deployed to GitHub Pages at https://supernsh.github.io/wake-lock/.

No bridge has run on a real device, browser or desktop session in CI: runtime behavior of the platform bridges stays unverified on real hardware. [docs/parity.md](docs/parity.md) tracks the evidence.

## Development

Nothing builds on a developer's machine. Compile, test and package in CI, and read the results with `gh run`. `cargo fmt` is the only local command the repo expects.

## License

MIT, as in [LICENSE](LICENSE).

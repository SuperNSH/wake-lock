# nsh-wake-lock

Keep the screen or the machine awake while the app needs it, and release it reliably.

Part of the Native Shell (NSH) capability set. Same layout as the other SuperNSH repos: a Rust crate, an NSH 0.8 native module, docs in `docs/`, CI on GitHub Actions, and a web status page on GitHub Pages at https://supernsh.github.io/wake-lock/.

## Install

```sh
cargo add nsh-wake-lock
```

In an NSH app, add it as a dependency (`nsh add nsh-wake-lock` once published, or a `"dependencies"` path while developing) and import the backend:

```tsx
import { WakeLock } from "nsh-wake-lock";
import { rustBackend } from "nsh-wake-lock/rust";

const lock = new WakeLock(rustBackend());
const guard = await lock.acquire({ display: true });
guard.release();
```

## Native module

`crates/nsh-wake-lock` is an NSH 0.8 native module. `#[native_module("nsh-wake-lock/native")]` registers `NativeWakeLock`; `tsx/rust.ts` adapts it to the package's `WakeLockBackend`. The crate exports `nsh-wake-lock` (the TSX API), `nsh-wake-lock/rust` (the native backend) and `nsh-wake-lock/memory` (the in-memory backend).

`NativeWakeLock` allocates its own ids with an `AtomicU64` and maps them to guards, so the public Rust API needs no `LockId` accessor. `release(id)` is synchronous, which keeps `WakeLockGuard.release()` synchronous in TypeScript. An unknown id throws `ERR_WAKE_LOCK_NOT_ACQUIRED`; the all-false options check stays in `WakeLock::acquire`, so the class rejects `ERR_WAKE_LOCK_INVALID_ARGUMENT` without touching the backend.

## Status

**Implemented; Rust and TypeScript tests and per-target compile checks verified by CI.** CI run [43053190833](https://github.com/SuperNSH/wake-lock/actions/runs/43053190833) on `master` (commit 7fb7a61) passed every job: `rust` (fmt, clippy `-D warnings`, `cargo test --all-targets`), `typescript` (typecheck, vitest) and the lib-only clippy checks for aarch64-apple-ios-sim, x86_64-pc-windows-gnu, x86_64-unknown-linux-gnu, wasm32-unknown-unknown and aarch64-linux-android. Red-first: [run 44401086183](https://github.com/SuperNSH/wake-lock/actions/runs/44401086183) covers the pre-existing library tests only; it broke Drop's release, the TS release-once guard and the TS argument check on purpose, and `drop_releases_the_lock`, `unwind_releases_the_lock`, `failed_release_on_drop_does_not_panic` (Rust) and `explicit_release_releases_exactly_once`, `all_false_options_are_invalid_argument` (TypeScript) failed. The Rust `all_false_options_are_invalid_argument` was not seen failing. No bridge has run on a device, browser or desktop session: runtime behavior of the platform bridges is unverified and stays blocked on real hardware. [docs/parity.md](docs/parity.md) tracks the evidence.

CI run [47424788485](https://github.com/SuperNSH/wake-lock/actions/runs/47424788485) on PR #1 (commit c7ad829, 2026-12-04) passed the native module's gates: the `package` job (`cargo package` and `nsh add --path` + `nsh check` + `nsh build` on the packaged crate), the `typescript` job (`nsh check`, `nsh build`, `nsh test`, `npm run typecheck` over the app and spec tsconfigs, and `npm test` on the package app), `rust` on Linux, macOS and Windows, and all five `cross-check` jobs. CI run [47441736841](https://github.com/SuperNSH/wake-lock/actions/runs/47441736841) on PR #2 (commit 9c81d37, 2026-12-04) passed the same gates, and manual run [47441728928](https://github.com/SuperNSH/wake-lock/actions/runs/47441728928) packaged the demo for all nine targets: macOS, Linux and Windows on arm64 and x86_64, the iOS simulator, Android and web. The `demo` matrix runs on `master` and on manual dispatches with the `demo` input, so pull requests can run it through that dispatch. The red-first run covers only the pre-existing library tests; the native tests have no red-first run. No radio, device or emulator run is claimed.

## Approach

The brief's recommended path, built: keepawake-rs behavior on desktop, the native idle timer and window flag on mobile, the Screen Wake Lock API on web. Acquire a guard and release it on drop. The same behavior is wrapped as an NSH native module: `NativeWakeLock` owns the guards, hands TypeScript numeric ids, and releases synchronously. See [docs/decisions.md](docs/decisions.md).

## Layout

- `crates/nsh-wake-lock/`: the Rust crate and native module — API in `lib.rs`, `options.rs`, `error.rs`, `backend.rs`, `lock.rs`, `fake.rs`, the NSH class in `native.rs`, platform bridges under `src/platform/`, and the module's TSX in `tsx/` (`rust.ts` is the native backend). Behavior tests land in `tests/`.
- `packages/nsh-wake-lock/`: the TypeScript package — `src/` (errors, options, backend, lock, tags, web, memory), the test app (`App.tsx`, `nsh.json`) and its `nsh test` suite in `tests/app.test.tsx`; pure unit tests are `tests/*.spec.ts` for vitest.
- `examples/demo/`: an NSH app that acquires and releases a display lock through `rustBackend()`.
- `docs/`: `brief.md` (research), `goals.md` (acceptance criteria, error codes, edge cases), `decisions.md`, `parity.md` (status).
- `scripts/check-nsh-add.sh`: packages the crate, adds it to a temporary app with `nsh add --path`, and checks that the app builds.
- `site/`: static status page, published by `.github/workflows/pages.yml`.
- `.github/workflows/ci.yml`: format, Rust, package, TypeScript, cross-target checks and the demo packaging matrix.

## Checks

Nothing is built on a developer machine. CI remains the acceptance gate. CI runs: `cargo fmt --all -- --check`; `cargo clippy --all-targets -- -D warnings`; `cargo test --all-targets`; `scripts/publish-crates.sh verify`; `scripts/check-nsh-add.sh`; `nsh check`, `nsh build` (warnings fail) and `nsh test` in `packages/nsh-wake-lock`; `npm run typecheck` over the app and spec tsconfigs, and `npm test` there; lib-only `cargo clippy` for aarch64-apple-ios-sim, aarch64-linux-android, wasm32-unknown-unknown, x86_64-pc-windows-gnu and x86_64-unknown-linux-gnu; and `nsh package` for the demo on macOS, Linux, Windows, the iOS simulator, Android and web. Bridge runtime behavior is not exercised on runners, and no claim may say it was.

## Licence

MIT. See [LICENSE](LICENSE).

Repository: https://github.com/SuperNSH/wake-lock

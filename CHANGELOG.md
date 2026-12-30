# Changelog

## [0.7.1] - 2026-12-30

- Require NSH 0.12.0.

## [0.7.0] - 2026-12-28

### Fixed

- Android: locks work in NSH apps. The screen flag is set on the app's visible activity and again when an activity resumes. `idle` and `sleep` take a partial wake lock, which adds `android.permission.WAKE_LOCK`.
- Windows: a display or sleep lock no longer lets an idle machine go to sleep.
- macOS: `sleep` also holds on battery.
- iOS: `idle` turns the idle timer off, and `is_active` counts the locks of this library.
- Linux: the display lock falls back to the GNOME session manager and the desktop portal. `idle` and `sleep` also tell GNOME not to suspend, and use the portal on systems without logind.
- Web: a lock that the browser took back is requested again when the page shows. In TSX the request times out after 10 seconds.
- TSX: `enable()` takes a lost lock again, and a `disable()` that fails no longer leaves it stuck.

### Changed

- Breaking: on iOS and the web, `sleep` is refused with `ERR_WAKE_LOCK_NOT_SUPPORTED`. Before, it succeeded and did nothing, or took a screen lock.
- Breaking: on Linux, `is_supported` checks that a service for locks exists. A missing service is `ERR_WAKE_LOCK_NOT_SUPPORTED`.
- TSX: `idle` takes the screen lock on the web instead of being refused, and the tag helpers use the native backend by default.

### Added

- `LockId::new` is public, so an app can write its own `Backend`.

The macOS and iOS simulator jobs' commands passed locally on 2026-12-28 while GitHub's macOS runners were busy.

## [0.6.0] - 2026-12-27

- Require NSH 0.11.1.

## [0.5.0] - 2026-12-24

- Require NSH 0.11.0.

## [0.4.0] - 2026-12-18

- Require NSH 0.10.1.

## [0.3.0] - 2026-12-09

- iOS: re-assert the idle timer when the app returns to the foreground, so a held display lock survives backgrounding.
- TSX: `new WakeLock()` now uses the native backend when the constructor gets no backend.
- Require NSH 0.9.
- CI run [48341568801](https://github.com/SuperNSH/wake-lock/actions/runs/48341568801) passed every Linux, Windows, Android and web job; with GitHub's macOS runners unavailable, the macOS and iOS jobs' commands passed locally on 2026-12-09.

## [0.2.1] - 2026-12-05

- Use Android-safe app ids in the demo and test apps, so both package for Android.
- Pin `wasm-bindgen` `=0.2.129` and `js-sys` `=0.3.106` for NSH 0.8's web runtime, whose function table check rejects the versions a caret range resolves.
- CI: PR run [47441736841](https://github.com/SuperNSH/wake-lock/actions/runs/47441736841) passed the package, TypeScript, Rust and cross-target gates; manual run [47441728928](https://github.com/SuperNSH/wake-lock/actions/runs/47441728928) packaged the demo for all nine targets (2026-12-04).

## [0.2.0] - 2026-12-05

- Add the NSH 0.8 native module: `#[native_module("nsh-wake-lock/native")]` with `#[class]` `NativeWakeLock`, crate-owned lock ids, synchronous `release`, `nsh.json` exports and `rustBackend()` in `tsx/`.
- Add the package test app and `nsh test` suite, the demo, `scripts/check-nsh-add.sh`, and CI jobs for format, Rust, package, TypeScript, cross-target checks and demo packaging.
- Move vitest unit tests to `*.spec.ts`; `asWakeLockError` preserves native error codes.
- CI run [47424788485](https://github.com/SuperNSH/wake-lock/actions/runs/47424788485) passed the native module gates (2026-12-04).

## [0.1.0] - 2026-11-24

- First release on crates.io.

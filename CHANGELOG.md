# Changelog

## [Unreleased]

- Add the NSH 0.8 native module: `#[native_module("nsh-wake-lock/native")]`, `NativeWakeLock` and `NativeWakeLockOptions`, crate `nsh.json` exports, and `rustBackend()` in `tsx/`.
- Allocate class-owned lock ids and keep `release(id)` synchronous; an unknown id throws `ERR_WAKE_LOCK_NOT_ACQUIRED`.
- Add the package test app and `nsh test` suite, the demo that uses `rustBackend()`, `scripts/check-nsh-add.sh`, and CI jobs for format, Rust, package, TypeScript, cross-target checks and demo packaging.
- Move vitest unit tests to `*.spec.ts` so `nsh test` does not run them in the NSH runtime; preserve native error codes in `asWakeLockError`.

## [0.1.0] - 2026-11-24

- First release on crates.io.

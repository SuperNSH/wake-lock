# Changelog

## [0.2.0] - 2026-12-05

- Add the NSH 0.8 native module: `#[native_module("nsh-wake-lock/native")]` with `#[class]` `NativeWakeLock`, crate-owned lock ids, synchronous `release`, `nsh.json` exports and `rustBackend()` in `tsx/`.
- Add the package test app and `nsh test` suite, the demo, `scripts/check-nsh-add.sh`, and CI jobs for format, Rust, package, TypeScript, cross-target checks and demo packaging.
- Move vitest unit tests to `*.spec.ts`; `asWakeLockError` preserves native error codes.
- CI run [47424788485](https://github.com/SuperNSH/wake-lock/actions/runs/47424788485) passed the native module gates (2026-12-04).

## [0.1.0] - 2026-11-24

- First release on crates.io.

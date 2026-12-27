---
title: Rust & TSX API
summary: Public exports of the nsh-wake-lock crate and TSX package.
---

## Rust

| Export | Purpose |
|---|---|
| `WakeLock` | `new`, `with_backend`, `is_supported`, `acquire`, `is_active` |
| `WakeLockGuard` | `release`; releases on drop |
| `WakeLockOptions` | `display`, `idle`, `sleep`, `reason`, `app_name`, `app_reverse_domain` |
| `WakeLockError`, `ErrorKind` | `kind`, `status`, `code` |
| `Backend`, `BackendFuture`, `LockId` | backend trait and its types |
| `FakeBackend` | test backend |
| `NativeWakeLock`, `NativeWakeLockOptions` | native module behind `nsh-wake-lock/native` |

`WakeLockOptions` is non-exhaustive. Build it with `Default` and set fields. `LockId` cannot be created outside the crate, so for tests use `FakeBackend` and not your own `Backend`.

## TSX

| Import | Exports |
|---|---|
| `nsh-wake-lock` | `WakeLock`, `WakeLockGuard`, `WakeLockOptions`, `LockHandle`, `WakeLockBackend`, `rustBackend`, `webBackend` |
| `nsh-wake-lock` | `enable`, `disable`, `toggle`, `activateKeepAwakeAsync`, `deactivateKeepAwake`, `isAvailableAsync`, `setTagBackend`, `ExpoKeepAwakeTag` |
| `nsh-wake-lock` | `WakeLockError`, `WakeLockErrorCode`, `wakeLockError`, `asWakeLockError`, `MESSAGES` |
| `nsh-wake-lock/rust` | `rustBackend` |
| `nsh-wake-lock/memory` | `memoryBackend`, `MemoryBackend`, `MemoryBackendConfig` |

## Error codes

`ERR_WAKE_LOCK_NOT_SUPPORTED`, `ERR_WAKE_LOCK_INVALID_ARGUMENT`, `ERR_WAKE_LOCK_NO_ACTIVITY`, `ERR_WAKE_LOCK_BACKGROUNDED`, `ERR_WAKE_LOCK_TIMEOUT`, `ERR_WAKE_LOCK_NOT_ACQUIRED`, `ERR_WAKE_LOCK_BACKEND`.

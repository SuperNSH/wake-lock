---
title: Overview & Installation
summary: Keep the screen or system awake from Native Shell Rust and TSX apps.
---

## What it is

`nsh-wake-lock` stops the display or the system from sleeping while your app needs it. You ask for a lock, get a guard back, and release the guard when you are done. The Rust crate and the TSX package use the same option names and error codes.

## Installation

```bash
# TSX
nsh add nsh-wake-lock

# Rust
cargo add nsh-wake-lock
```

## Quick Start

```tsx
import { WakeLock } from "nsh-wake-lock";
import { rustBackend } from "nsh-wake-lock/rust";

const lock = new WakeLock(rustBackend());

export async function readRecipe(): Promise<void> {
  const guard = await lock.acquire({ display: true, reason: "Reading a recipe" });
  guard.release();
}
```
```rust
use nsh_wake_lock::{WakeLock, WakeLockError, WakeLockOptions};

pub async fn read_recipe() -> Result<(), WakeLockError> {
    let mut options = WakeLockOptions::default();
    options.display = true;
    let guard = WakeLock::new().acquire(&options).await?;
    guard.release()
}
```

## Platform support

| Platform | `display` | `idle` | `sleep` |
|---|---|---|---|
| macOS | prevents display sleep | prevents idle system sleep | prevents system sleep |
| iOS | disables the idle timer | recorded only, no effect | recorded only, no effect |
| Android | keeps the current window's screen on | no effect | no effect |
| Windows | display required | system required | away mode required |
| Linux | `org.freedesktop.ScreenSaver` | logind inhibitor | logind inhibitor |
| Web, Rust | screen wake lock | screen wake lock | screen wake lock |
| Web, TSX `webBackend()` | screen wake lock | not supported | not supported |

On other targets the Rust crate returns `ERR_WAKE_LOCK_NOT_SUPPORTED`.

## Limits

- On iOS and Android, `idle` and `sleep` are accepted but do not keep the device awake. Request `display`.
- On iOS, asking for a lock while the app is in the background fails with `ERR_WAKE_LOCK_BACKGROUNDED`.
- On Android, a lock needs a current activity. If the activity is recreated, the new window is not flagged again.
- Browsers drop the screen lock when the page is hidden. It is not taken again for you.
- On Linux, `isSupported()` only checks the system bus, so a missing screen saver service can still fail at acquire time.
- The project README says runtime behavior has not been checked on real devices or browsers.

Next: [Keep the device awake](/wake-lock/latest/docs/guides/keep-awake/).

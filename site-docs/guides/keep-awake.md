---
title: Keep the Device Awake
summary: Acquire a lock for the length of a task, release it, and handle the errors.
---

## Hold a lock for one task

Take the lock when the work starts and release it when the work ends, including when it fails. At least one of `display`, `idle` or `sleep` must be true, otherwise you get `ERR_WAKE_LOCK_INVALID_ARGUMENT`.

```tsx
import { WakeLock } from "nsh-wake-lock";
import { rustBackend } from "nsh-wake-lock/rust";

const lock = new WakeLock(rustBackend());

export async function whileAwake(task: () => Promise<void>): Promise<void> {
  const guard = await lock.acquire({ display: true, idle: true, reason: "Exporting video" });
  try {
    await task();
  } finally {
    guard.release();
  }
}
```
```rust
use nsh_wake_lock::{WakeLock, WakeLockError, WakeLockOptions};

pub async fn while_awake<F>(task: F) -> Result<(), WakeLockError>
where
    F: std::future::Future<Output = ()>,
{
    let mut options = WakeLockOptions::default();
    options.display = true;
    options.idle = true;
    options.reason = Some("Exporting video".to_owned());
    let guard = WakeLock::new().acquire(&options).await?;
    task.await;
    guard.release()
}
```

In Rust, dropping the guard also releases the lock, but any release error is lost. In TSX nothing releases the lock for you. Calling `release()` a second time does nothing.

`reason`, `appName` and `appReverseDomain` describe the lock to the operating system. How much of this shows up depends on the platform. On macOS only the reason is used, and you can see it with `pmset -g assertions`.

## Handle errors

```tsx
import { asWakeLockError, WakeLock } from "nsh-wake-lock";
import { rustBackend } from "nsh-wake-lock/rust";

const lock = new WakeLock(rustBackend());

export async function tryKeepOn(): Promise<string> {
  try {
    const guard = await lock.acquire({ display: true });
    guard.release();
    return "ok";
  } catch (error) {
    return asWakeLockError(error).code;
  }
}
```
```rust
use nsh_wake_lock::{WakeLock, WakeLockOptions};

pub async fn try_keep_on() -> &'static str {
    let mut options = WakeLockOptions::default();
    options.display = true;
    match WakeLock::new().acquire(&options).await {
        Ok(_guard) => "ok",
        Err(error) => error.code(),
    }
}
```

## Toggle without keeping a guard

The TSX package also has helpers shaped like Expo Keep Awake and Wakelock Plus: `enable`, `disable`, `toggle`, `activateKeepAwakeAsync` and `deactivateKeepAwake`. They take display locks and use the browser backend by default. In a native app, call `setTagBackend(rustBackend())` first.

```tsx
import { activateKeepAwakeAsync, deactivateKeepAwake, setTagBackend } from "nsh-wake-lock";
import { rustBackend } from "nsh-wake-lock/rust";

setTagBackend(rustBackend());

export async function startRecipe(): Promise<void> {
  await activateKeepAwakeAsync("recipe");
}

export async function finishRecipe(): Promise<void> {
  await deactivateKeepAwake("recipe");
}
```

Releasing a tag that was never activated rejects with `ERR_WAKE_LOCK_NOT_ACQUIRED`.

## Test without a device

In TSX, `memoryBackend` from `nsh-wake-lock/memory` counts acquires and releases. In Rust, `FakeBackend` does the same through `WakeLock::with_backend`.

```tsx
import { WakeLock } from "nsh-wake-lock";
import { memoryBackend } from "nsh-wake-lock/memory";

const backend = memoryBackend();
const lock = new WakeLock(backend);
```
```rust
use nsh_wake_lock::{FakeBackend, WakeLock};

pub fn fake_lock() -> (FakeBackend, WakeLock) {
    let backend = FakeBackend::new();
    (backend.clone(), WakeLock::with_backend(backend))
}
```

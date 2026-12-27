use nsh_wake_lock::{WakeLock, WakeLockError, WakeLockGuard, WakeLockOptions};

pub async fn keep_screen_on() -> Result<WakeLockGuard, WakeLockError> {
    let mut options = WakeLockOptions::default();
    options.display = true;
    WakeLock::new().acquire(&options).await
}

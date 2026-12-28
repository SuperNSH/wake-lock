use std::future::ready;

use nsh_wake_lock::{Backend, BackendFuture, LockId, WakeLock, WakeLockError, WakeLockOptions};

struct SevenBackend;

impl Backend for SevenBackend {
    fn is_supported(&self) -> BackendFuture<'_, Result<bool, WakeLockError>> {
        Box::pin(ready(Ok(true)))
    }

    fn acquire(&self, _: &WakeLockOptions) -> BackendFuture<'_, Result<LockId, WakeLockError>> {
        Box::pin(ready(Ok(LockId::new(7))))
    }

    fn release(&self, id: LockId) -> Result<(), WakeLockError> {
        assert_eq!(id, LockId::new(7));
        Ok(())
    }

    fn is_active(&self) -> BackendFuture<'_, Result<bool, WakeLockError>> {
        Box::pin(ready(Ok(false)))
    }
}

#[tokio::test]
async fn a_backend_outside_the_crate_issues_its_own_ids() {
    let mut options = WakeLockOptions::default();
    options.display = true;
    let guard = WakeLock::with_backend(SevenBackend)
        .acquire(&options)
        .await
        .unwrap();
    guard.release().unwrap();
}

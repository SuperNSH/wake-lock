use std::{
    collections::HashMap,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use nsh_core::prelude::*;

use crate::{ErrorKind, WakeLock, WakeLockError, WakeLockGuard, WakeLockOptions};

/// Options passed to [`NativeWakeLock::acquire`]. Unset flags request no lock of that kind.
#[derive(JsObject, Clone, Debug, Default)]
pub struct NativeWakeLockOptions {
    /// Prevents the display from sleeping.
    pub display: Option<bool>,
    /// Prevents idle system sleep while the app runs.
    pub idle: Option<bool>,
    /// Prevents system sleep outright.
    pub sleep: Option<bool>,
    /// Why the app holds the lock, as tools such as `pmset -g assertions` show it.
    pub reason: Option<String>,
    /// The app's display name.
    pub app_name: Option<String>,
    /// The app's reverse domain, Android's convention.
    pub app_reverse_domain: Option<String>,
}

/// Native wake-lock handle exposed to TSX.
#[class]
pub struct NativeWakeLock {
    lock: WakeLock,
    guards: Mutex<HashMap<u64, WakeLockGuard>>,
    next: AtomicU64,
}

#[class]
impl NativeWakeLock {
    /// Creates a new native wake-lock handle.
    pub fn new() -> NativeWakeLock {
        Self::from_lock(WakeLock::new())
    }

    /// Returns whether the platform or browser can hold a wake lock.
    pub async fn is_supported(this: Instance<Self>) -> Result<bool, JsError> {
        let lock = this.with(|native| native.lock.clone());
        lock.is_supported().await.map_err(into_js)
    }

    /// Takes the lock the options request and resolves its id. Pass the id to `release`.
    pub async fn acquire(
        this: Instance<Self>,
        options: Option<NativeWakeLockOptions>,
    ) -> Result<u64, JsError> {
        let lock = this.with(|native| native.lock.clone());
        let options = to_options(options.unwrap_or_default());
        let guard = lock.acquire(&options).await.map_err(into_js)?;
        Ok(this.with(|native| native.insert(guard)))
    }

    /// Releases the lock with this id. Throws `ERR_WAKE_LOCK_NOT_ACQUIRED` for an unknown id.
    pub fn release(&self, id: u64) -> Result<(), JsError> {
        let guard = self
            .guards
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id)
            .ok_or_else(|| into_js(WakeLockError::new(ErrorKind::NotAcquired)))?;
        guard.release().map_err(into_js)
    }

    /// Returns whether the wake-lock service still holds a lock.
    pub async fn is_active(this: Instance<Self>) -> Result<bool, JsError> {
        let lock = this.with(|native| native.lock.clone());
        lock.is_active().await.map_err(into_js)
    }
}

impl Default for NativeWakeLock {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for NativeWakeLock {
    fn drop(&mut self) {
        let guards = self
            .guards
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        for (_, guard) in guards.drain() {
            // A drop must not panic while the handle is going away.
            let _ = guard.release();
        }
    }
}

impl NativeWakeLock {
    fn from_lock(lock: WakeLock) -> Self {
        Self {
            lock,
            guards: Mutex::new(HashMap::new()),
            next: AtomicU64::new(0),
        }
    }

    #[cfg(test)]
    fn with_backend(backend: impl crate::Backend + 'static) -> Self {
        Self::from_lock(WakeLock::with_backend(backend))
    }

    fn insert(&self, guard: WakeLockGuard) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.guards
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, guard);
        id
    }

    #[cfg(test)]
    async fn acquire_id(&self, options: NativeWakeLockOptions) -> Result<u64, JsError> {
        let guard = self
            .lock
            .acquire(&to_options(options))
            .await
            .map_err(into_js)?;
        Ok(self.insert(guard))
    }

    #[cfg(test)]
    async fn active(&self) -> Result<bool, JsError> {
        self.lock.is_active().await.map_err(into_js)
    }
}

fn to_options(options: NativeWakeLockOptions) -> WakeLockOptions {
    WakeLockOptions {
        display: options.display.unwrap_or(false),
        idle: options.idle.unwrap_or(false),
        sleep: options.sleep.unwrap_or(false),
        reason: options.reason,
        app_name: options.app_name,
        app_reverse_domain: options.app_reverse_domain,
    }
}

fn into_js(error: WakeLockError) -> JsError {
    JsError::Error(error.kind().message().to_owned()).with_code(error.code())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FakeBackend;

    const KINDS: [ErrorKind; 7] = [
        ErrorKind::NotSupported,
        ErrorKind::InvalidArgument,
        ErrorKind::NoActivity,
        ErrorKind::Backgrounded,
        ErrorKind::Timeout,
        ErrorKind::NotAcquired,
        ErrorKind::Backend,
    ];

    #[test]
    fn options_map_to_the_lock_options() {
        let options = to_options(NativeWakeLockOptions {
            display: Some(true),
            idle: Some(false),
            sleep: Some(true),
            reason: Some("Encoding the last chapter".to_owned()),
            app_name: Some("NSH Encoder".to_owned()),
            app_reverse_domain: Some("io.github.supernsh.encoder".to_owned()),
        });

        assert_eq!(
            options,
            WakeLockOptions {
                display: true,
                idle: false,
                sleep: true,
                reason: Some("Encoding the last chapter".to_owned()),
                app_name: Some("NSH Encoder".to_owned()),
                app_reverse_domain: Some("io.github.supernsh.encoder".to_owned()),
            }
        );
    }

    #[test]
    fn unset_options_request_no_lock() {
        assert_eq!(
            to_options(NativeWakeLockOptions::default()),
            WakeLockOptions::default()
        );
    }

    #[test]
    fn every_kind_maps_to_its_stable_code() {
        for kind in KINDS {
            let error = into_js(WakeLockError::new(kind));
            assert_eq!(error.code(), Some(kind.code()));
            assert_eq!(error.message(), kind.message());
        }
    }

    #[tokio::test]
    async fn class_methods_acquire_and_release_through_the_instance() {
        let backend = FakeBackend::new();
        let native = Instance::new(NativeWakeLock::with_backend(backend.clone()));

        assert!(NativeWakeLock::is_supported(native.clone()).await.unwrap());
        let id = NativeWakeLock::acquire(
            native.clone(),
            Some(NativeWakeLockOptions {
                display: Some(true),
                ..NativeWakeLockOptions::default()
            }),
        )
        .await
        .unwrap();
        assert!(backend.last_options().unwrap().display);
        assert!(NativeWakeLock::is_active(native.clone()).await.unwrap());

        native.with(|native| native.release(id)).unwrap();
        assert!(!NativeWakeLock::is_active(native.clone()).await.unwrap());
        assert_eq!(backend.releases(), 1);
    }

    #[tokio::test]
    async fn releasing_an_unknown_id_reports_not_acquired() {
        let backend = FakeBackend::new();
        let native = NativeWakeLock::with_backend(backend.clone());

        let error = native.release(42).unwrap_err();

        assert_eq!(error.code(), Some("ERR_WAKE_LOCK_NOT_ACQUIRED"));
        assert_eq!(backend.releases(), 0);
    }

    #[tokio::test]
    async fn two_locks_release_one_at_a_time() {
        let backend = FakeBackend::new();
        let native = NativeWakeLock::with_backend(backend.clone());
        let first = native
            .acquire_id(NativeWakeLockOptions {
                display: Some(true),
                ..NativeWakeLockOptions::default()
            })
            .await
            .unwrap();
        let second = native
            .acquire_id(NativeWakeLockOptions {
                sleep: Some(true),
                ..NativeWakeLockOptions::default()
            })
            .await
            .unwrap();

        assert_ne!(first, second);
        native.release(first).unwrap();
        assert_eq!(backend.releases(), 1);
        assert!(native.active().await.unwrap());

        native.release(second).unwrap();
        assert_eq!(backend.releases(), 2);
        assert!(!native.active().await.unwrap());
    }

    #[tokio::test]
    async fn all_false_options_are_refused_without_acquiring() {
        let backend = FakeBackend::new();
        let native = NativeWakeLock::with_backend(backend.clone());

        let error = native
            .acquire_id(NativeWakeLockOptions::default())
            .await
            .unwrap_err();

        assert_eq!(error.code(), Some("ERR_WAKE_LOCK_INVALID_ARGUMENT"));
        assert_eq!(backend.acquires(), 0);
    }

    #[tokio::test]
    async fn drop_releases_the_remaining_locks() {
        let backend = FakeBackend::new();
        {
            let native = NativeWakeLock::with_backend(backend.clone());
            native
                .acquire_id(NativeWakeLockOptions {
                    display: Some(true),
                    ..NativeWakeLockOptions::default()
                })
                .await
                .unwrap();
        }

        assert_eq!(backend.releases(), 1);
        assert!(backend.active_ids().is_empty());
    }
}

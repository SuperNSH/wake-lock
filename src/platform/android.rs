pub(crate) use window::backend;

mod window {
    use std::{
        collections::HashMap,
        future::ready,
        panic::{AssertUnwindSafe, catch_unwind},
        sync::{Arc, Mutex, MutexGuard, PoisonError},
        time::Duration,
    };

    use nsh::{
        jni::{
            JNIEnv,
            errors::Result as JniResult,
            objects::{GlobalRef, JObject, JValue, WeakRef},
            sys::jint,
        },
        proxy::{self, Proxy},
    };
    use nsh_core::element::run_on_main_thread;

    use crate::{
        backend::{Backend, BackendFuture, LockId},
        error::{ErrorKind, WakeLockError},
        options::WakeLockOptions,
        platform::deadline::within,
    };

    const FLAG_KEEP_SCREEN_ON: jint = 0x0000_0080;
    const PARTIAL_WAKE_LOCK: jint = 1;
    const UI_BOUND: Duration = Duration::from_secs(10);

    pub(crate) fn backend() -> Arc<dyn Backend> {
        Arc::new(AndroidBackend {
            shared: Arc::default(),
        })
    }

    struct AndroidBackend {
        shared: Arc<Shared>,
    }

    #[derive(Default)]
    struct Shared {
        state: Mutex<State>,
    }

    #[derive(Default)]
    struct State {
        next_id: u64,
        held: HashMap<LockId, Held>,
        flagged: Vec<WeakRef>,
        lifecycle: Option<Arc<Proxy>>,
        sync: Option<Arc<Proxy>>,
    }

    struct Held {
        display: bool,
        cpu: Option<GlobalRef>,
    }

    impl Shared {
        fn state(&self) -> MutexGuard<'_, State> {
            self.state.lock().unwrap_or_else(PoisonError::into_inner)
        }

        fn wants_screen(&self) -> bool {
            self.state().held.values().any(|held| held.display)
        }
    }

    struct Pending<'a> {
        backend: &'a AndroidBackend,
        id: Option<LockId>,
    }

    impl Drop for Pending<'_> {
        fn drop(&mut self) {
            if let Some(id) = self.id.take() {
                let _ = self.backend.release(id);
            }
        }
    }

    fn java_failure<T>(result: JniResult<T>) -> Result<T, WakeLockError> {
        result.map_err(|_| WakeLockError::new(ErrorKind::Backend))
    }

    fn hold_cpu(options: &WakeLockOptions) -> Result<GlobalRef, WakeLockError> {
        let tag = format!(
            "{}:{}",
            options
                .app_reverse_domain
                .as_deref()
                .unwrap_or("io.github.supernsh.wake-lock"),
            options.app_name.as_deref().unwrap_or("nsh-wake-lock"),
        );
        let application = catch_unwind(ndk_context::android_context)
            .map_err(|_| WakeLockError::new(ErrorKind::NoActivity))?
            .context();
        java_failure(nsh::with_env(|env| {
            // SAFETY: ndk-context holds a global reference to the Application for the life of
            // the process, and a JObject does not delete what it wraps.
            let context = unsafe { JObject::from_raw(application.cast()) };
            let service = env.new_string("power")?;
            let power = env
                .call_method(
                    &context,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&service)],
                )?
                .l()?;
            let tag = env.new_string(&tag)?;
            let lock = env
                .call_method(
                    &power,
                    "newWakeLock",
                    "(ILjava/lang/String;)Landroid/os/PowerManager$WakeLock;",
                    &[JValue::Int(PARTIAL_WAKE_LOCK), JValue::Object(&tag)],
                )?
                .l()?;
            env.call_method(&lock, "setReferenceCounted", "(Z)V", &[JValue::Bool(0)])?;
            env.call_method(&lock, "acquire", "()V", &[])?;
            env.new_global_ref(&lock)
        }))
    }

    fn release_cpu(lock: &GlobalRef) -> Result<(), WakeLockError> {
        java_failure(nsh::with_env(|env| {
            env.call_method(lock.as_obj(), "release", "()V", &[])?;
            Ok(())
        }))
    }

    fn window_of<'local>(
        env: &mut JNIEnv<'local>,
        activity: &JObject<'_>,
    ) -> JniResult<JObject<'local>> {
        env.call_method(activity, "getWindow", "()Landroid/view/Window;", &[])?
            .l()
    }

    fn flag(env: &mut JNIEnv<'_>, shared: &Shared, activity: &JObject<'_>) -> JniResult<bool> {
        let window = window_of(env, activity)?;
        if window.is_null() {
            return Ok(false);
        }
        env.call_method(
            &window,
            "addFlags",
            "(I)V",
            &[JValue::Int(FLAG_KEEP_SCREEN_ON)],
        )?;
        let known = std::mem::take(&mut shared.state().flagged);
        let mut kept = Vec::with_capacity(known.len() + 1);
        for weak in known {
            if let Some(other) = weak.upgrade_local(env)?
                && !env.is_same_object(&other, activity)?
            {
                kept.push(weak);
            }
        }
        kept.extend(env.new_weak_ref(activity)?);
        shared.state().flagged.append(&mut kept);
        Ok(true)
    }

    fn sync_flags(env: &mut JNIEnv<'_>, shared: &Shared) -> JniResult<()> {
        if shared.wants_screen() {
            return Ok(());
        }
        let flagged = std::mem::take(&mut shared.state().flagged);
        for weak in flagged {
            if let Some(activity) = weak.upgrade_local(env)? {
                let window = window_of(env, &activity)?;
                if !window.is_null() {
                    env.call_method(
                        &window,
                        "clearFlags",
                        "(I)V",
                        &[JValue::Int(FLAG_KEEP_SCREEN_ON)],
                    )?;
                }
            }
        }
        Ok(())
    }

    fn follow_activities(
        env: &mut JNIEnv<'_>,
        shared: &Arc<Shared>,
        activity: &JObject<'_>,
    ) -> JniResult<()> {
        if shared.state().lifecycle.is_some() {
            return Ok(());
        }
        let weak = Arc::downgrade(shared);
        let callbacks = proxy::implement(
            env,
            &["android.app.Application$ActivityLifecycleCallbacks"],
            move |env, method, args| {
                if method == "onActivityResumed"
                    && let Some(shared) = weak.upgrade()
                    && shared.wants_screen()
                {
                    let resumed = env.get_object_array_element(args, 0)?;
                    flag(env, &shared, &resumed)?;
                }
                Ok(None)
            },
        )?;
        let application = env
            .call_method(
                activity,
                "getApplication",
                "()Landroid/app/Application;",
                &[],
            )?
            .l()?;
        env.call_method(
            &application,
            "registerActivityLifecycleCallbacks",
            "(Landroid/app/Application$ActivityLifecycleCallbacks;)V",
            &[JValue::Object(callbacks.as_obj())],
        )?;
        shared.state().lifecycle = Some(Arc::new(callbacks));
        Ok(())
    }

    fn flag_presenting_activity(shared: &Arc<Shared>) -> Result<(), WakeLockError> {
        let flagged = java_failure(nsh::with_env(|env| {
            let Some(activity) = nsh::presenting_activity(env)? else {
                return Ok(false);
            };
            follow_activities(env, shared, activity.as_obj())?;
            if !shared.wants_screen() {
                return Ok(true);
            }
            flag(env, shared, activity.as_obj())
        }))?;
        if flagged {
            Ok(())
        } else {
            Err(WakeLockError::new(ErrorKind::NoActivity))
        }
    }

    fn post_sync(shared: &Arc<Shared>) -> Result<(), WakeLockError> {
        java_failure(nsh::with_env(|env| {
            let existing = shared.state().sync.clone();
            let runnable = match existing {
                Some(runnable) => runnable,
                None => {
                    let weak = Arc::downgrade(shared);
                    let created = Arc::new(proxy::implement(
                        env,
                        &["java.lang.Runnable"],
                        move |env, _, _| {
                            if let Some(shared) = weak.upgrade() {
                                sync_flags(env, &shared)?;
                            }
                            Ok(None)
                        },
                    )?);
                    Arc::clone(shared.state().sync.get_or_insert(created))
                }
            };
            let looper = env
                .call_static_method(
                    "android/os/Looper",
                    "getMainLooper",
                    "()Landroid/os/Looper;",
                    &[],
                )?
                .l()?;
            let handler = env.new_object(
                "android/os/Handler",
                "(Landroid/os/Looper;)V",
                &[JValue::Object(&looper)],
            )?;
            env.call_method(
                &handler,
                "post",
                "(Ljava/lang/Runnable;)Z",
                &[JValue::Object(runnable.as_obj())],
            )?
            .z()
        }))
        .and_then(|posted| {
            if posted {
                Ok(())
            } else {
                Err(WakeLockError::new(ErrorKind::Backend))
            }
        })
    }

    async fn keep_screen_on(shared: &Arc<Shared>) -> Result<(), WakeLockError> {
        let target = Arc::clone(shared);
        // why: run_on_main_thread panics on a thread that NSH's engine does not run.
        let task = catch_unwind(AssertUnwindSafe(|| {
            run_on_main_thread(move || flag_presenting_activity(&target))
        }))
        .map_err(|_| WakeLockError::new(ErrorKind::NoActivity))?;
        within(UI_BOUND, task)
            .await?
            .map_err(|_| WakeLockError::new(ErrorKind::NoActivity))?
    }

    impl AndroidBackend {
        async fn acquire_lock(&self, options: WakeLockOptions) -> Result<LockId, WakeLockError> {
            let cpu = if options.idle || options.sleep {
                Some(hold_cpu(&options)?)
            } else {
                None
            };
            let id = {
                let mut state = self.shared.state();
                let id = LockId::new(state.next_id);
                state.next_id += 1;
                state.held.insert(
                    id,
                    Held {
                        display: options.display,
                        cpu,
                    },
                );
                id
            };
            let mut pending = Pending {
                backend: self,
                id: Some(id),
            };
            if options.display {
                keep_screen_on(&self.shared).await?;
            }
            pending.id = None;
            Ok(id)
        }
    }

    impl Backend for AndroidBackend {
        fn is_supported(&self) -> BackendFuture<'_, Result<bool, WakeLockError>> {
            let supported = nsh::with_env(|_| Ok(())).is_ok();
            Box::pin(ready(Ok::<bool, WakeLockError>(supported)))
        }

        fn acquire(
            &self,
            options: &WakeLockOptions,
        ) -> BackendFuture<'_, Result<LockId, WakeLockError>> {
            Box::pin(self.acquire_lock(options.clone()))
        }

        fn release(&self, id: LockId) -> Result<(), WakeLockError> {
            let (held, clear) = {
                let mut state = self.shared.state();
                let Some(held) = state.held.remove(&id) else {
                    return Err(WakeLockError::new(ErrorKind::NotAcquired));
                };
                let clear = held.display && !state.held.values().any(|other| other.display);
                (held, clear)
            };
            let cpu = held.cpu.as_ref().map_or(Ok(()), release_cpu);
            let screen = if clear {
                post_sync(&self.shared)
            } else {
                Ok(())
            };
            cpu.and(screen)
        }

        fn is_active(&self) -> BackendFuture<'_, Result<bool, WakeLockError>> {
            let active = !self.shared.state().held.is_empty();
            Box::pin(ready(Ok::<bool, WakeLockError>(active)))
        }
    }
}

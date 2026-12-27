use nsh_core::prelude::*;

#[native_module("wake-probe")]
fn native(registry: &mut Registry) {
    registry.class::<Probe>();
}

#[class]
pub struct Probe {}

#[class]
impl Probe {
    pub fn new() -> Probe {
        Probe {}
    }

    pub async fn screen_kept_on(this: Instance<Self>) -> Result<bool, JsError> {
        let _ = this;
        screen::kept_on().await
    }

    pub async fn set_screen_kept_on(this: Instance<Self>, on: bool) -> Result<(), JsError> {
        let _ = this;
        screen::set_kept_on(on).await
    }

    pub async fn recreate_activity(this: Instance<Self>) -> Result<(), JsError> {
        let _ = this;
        screen::recreate_activity().await
    }

    pub async fn activity_identity(this: Instance<Self>) -> Result<i32, JsError> {
        let _ = this;
        screen::activity_identity().await
    }
}

impl Default for Probe {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(dead_code)]
fn failed(why: impl std::fmt::Display) -> JsError {
    JsError::Error(why.to_string())
}

#[cfg(target_os = "android")]
mod screen {
    use nsh::jni::{
        JNIEnv,
        errors::Result as JniResult,
        objects::{JObject, JValue},
    };
    use nsh_core::{element::run_on_main_thread, prelude::JsError};

    use super::failed;

    async fn with_activity<R: Send + 'static>(
        work: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> JniResult<R> + Send + 'static,
    ) -> Result<R, JsError> {
        run_on_main_thread(move || {
            nsh::with_env(|env| match nsh::presenting_activity(env)? {
                Some(activity) => work(env, activity.as_obj()).map(Some),
                None => Ok(None),
            })
        })
        .await
        .map_err(failed)?
        .map_err(failed)?
        .ok_or_else(|| failed("no activity"))
    }

    pub async fn kept_on() -> Result<bool, JsError> {
        with_activity(|env, activity| {
            let window = env
                .call_method(activity, "getWindow", "()Landroid/view/Window;", &[])?
                .l()?;
            let attributes = env
                .call_method(
                    &window,
                    "getAttributes",
                    "()Landroid/view/WindowManager$LayoutParams;",
                    &[],
                )?
                .l()?;
            Ok(env.get_field(&attributes, "flags", "I")?.i()? & 0x80 != 0)
        })
        .await
    }

    pub async fn set_kept_on(_on: bool) -> Result<(), JsError> {
        Err(failed("iOS only"))
    }

    pub async fn recreate_activity() -> Result<(), JsError> {
        with_activity(|env, activity| {
            env.call_method(activity, "recreate", "()V", &[])?;
            Ok(())
        })
        .await
    }

    pub async fn activity_identity() -> Result<i32, JsError> {
        with_activity(|env, activity| {
            env.call_static_method(
                "java/lang/System",
                "identityHashCode",
                "(Ljava/lang/Object;)I",
                &[JValue::Object(activity)],
            )?
            .i()
        })
        .await
    }
}

#[cfg(target_os = "ios")]
mod screen {
    use std::ffi::{c_char, c_void};

    use nsh_core::{element::run_on_main_thread, prelude::JsError};

    use super::failed;

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
    }

    type Get = unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void;
    type Read = unsafe extern "C" fn(*mut c_void, *const c_void) -> c_char;
    type Write = unsafe extern "C" fn(*mut c_void, *const c_void, c_char);

    fn application() -> *mut c_void {
        // SAFETY: a NUL-terminated class and selector, and `sharedApplication` returns an object.
        unsafe {
            let send = std::mem::transmute::<unsafe extern "C" fn(), Get>(objc_msgSend);
            send(
                objc_getClass(c"UIApplication".as_ptr()),
                sel_registerName(c"sharedApplication".as_ptr()),
            )
        }
    }

    pub async fn kept_on() -> Result<bool, JsError> {
        run_on_main_thread(|| {
            // SAFETY: on the main thread; `isIdleTimerDisabled` returns a BOOL.
            unsafe {
                let send = std::mem::transmute::<unsafe extern "C" fn(), Read>(objc_msgSend);
                send(
                    application(),
                    sel_registerName(c"isIdleTimerDisabled".as_ptr()),
                ) != 0
            }
        })
        .await
        .map_err(failed)
    }

    pub async fn set_kept_on(on: bool) -> Result<(), JsError> {
        run_on_main_thread(move || {
            // SAFETY: on the main thread; `setIdleTimerDisabled:` takes a BOOL.
            unsafe {
                let send = std::mem::transmute::<unsafe extern "C" fn(), Write>(objc_msgSend);
                send(
                    application(),
                    sel_registerName(c"setIdleTimerDisabled:".as_ptr()),
                    c_char::from(on),
                )
            }
        })
        .await
        .map_err(failed)
    }

    pub async fn recreate_activity() -> Result<(), JsError> {
        Err(failed("Android only"))
    }

    pub async fn activity_identity() -> Result<i32, JsError> {
        Err(failed("Android only"))
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod screen {
    use nsh_core::prelude::JsError;

    use super::failed;

    pub async fn kept_on() -> Result<bool, JsError> {
        Err(failed("mobile only"))
    }

    pub async fn set_kept_on(_on: bool) -> Result<(), JsError> {
        Err(failed("iOS only"))
    }

    pub async fn recreate_activity() -> Result<(), JsError> {
        Err(failed("Android only"))
    }

    pub async fn activity_identity() -> Result<i32, JsError> {
        Err(failed("Android only"))
    }
}

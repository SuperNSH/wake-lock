use std::sync::{Arc, Mutex, PoisonError};

use nsh_base::theme;
use nsh_core::element::desktop::window;
use nsh_core::prelude::*;
use nsh_wake_lock::{WakeLock, WakeLockGuard, WakeLockOptions};

#[native_module("rust-app/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

#[component]
pub fn App() -> impl IntoElement {
    window().id("main").content(|| screen(WakeLock::new()))
}

pub fn screen(lock: WakeLock) -> impl IntoElement {
    let owner = Owner::current();
    let status = signal("idle".to_owned());
    let held: Arc<Mutex<Option<WakeLockGuard>>> = Arc::new(Mutex::new(None));
    let inflight = stored(None::<Spawned<()>>);

    let on_acquire = {
        let held = Arc::clone(&held);
        move || {
            let lock = lock.clone();
            let held = Arc::clone(&held);
            status.set("acquiring".to_owned());
            let task = owner.run(|| {
                spawn(async move {
                    let mut options = WakeLockOptions::default();
                    options.display = true;
                    options.reason = Some("Showing the wake-lock example".to_owned());
                    match lock.acquire(&options).await {
                        Ok(guard) => {
                            *held.lock().unwrap_or_else(PoisonError::into_inner) = Some(guard);
                            status.set("display lock held".to_owned());
                        }
                        Err(error) => status.set(error.code().to_owned()),
                    }
                })
            });
            drop(inflight.replace(Some(task)));
        }
    };

    let on_release = move || {
        let guard = held.lock().unwrap_or_else(PoisonError::into_inner).take();
        let Some(guard) = guard else {
            status.set("no lock held".to_owned());
            return;
        };
        match guard.release() {
            Ok(()) => status.set("display lock released".to_owned()),
            Err(error) => status.set(error.code().to_owned()),
        }
    };

    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_6()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(text("nsh-wake-lock"))
        .child(text(move || status.get()))
        .child(
            view()
                .test_id("acquire")
                .role(AccessibilityRole::Button)
                .label("Acquire")
                .on_press(on_acquire)
                .child(text("Acquire")),
        )
        .child(
            view()
                .test_id("release")
                .role(AccessibilityRole::Button)
                .label("Release")
                .on_press(on_release)
                .child(text("Release")),
        )
}

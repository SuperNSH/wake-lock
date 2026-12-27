#![cfg(target_arch = "wasm32")]

use js_sys::{Function, Promise};
use nsh_wake_lock::{WakeLock, WakeLockOptions};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

const FAKE: &str = r#"
const fake = { requests: 0, live: [], visibility: "visible" };
globalThis.__fake = fake;
Object.defineProperty(document, "visibilityState", { configurable: true, get: () => fake.visibility });
Object.defineProperty(navigator, "wakeLock", { configurable: true, value: {
  request: async () => {
    fake.requests += 1;
    const sentinel = new EventTarget();
    sentinel.released = false;
    sentinel.release = async () => {
      if (sentinel.released) return;
      sentinel.released = true;
      sentinel.dispatchEvent(new Event("release"));
    };
    fake.live.push(sentinel);
    return sentinel;
  },
} });
fake.show = async (visibility) => {
  fake.visibility = visibility;
  if (visibility === "hidden") for (const sentinel of fake.live) await sentinel.release();
  document.dispatchEvent(new Event("visibilitychange"));
};
"#;

const REMOVE_FAKE: &str =
    "delete navigator.wakeLock; delete document.visibilityState; delete globalThis.__fake;";

fn run(script: &str) -> JsValue {
    js_sys::eval(script).expect("the script runs")
}

fn number(script: &str) -> u32 {
    run(script).as_f64().expect("a number") as u32
}

async fn settle() {
    let tick = Function::new_with_args("resolve", "setTimeout(resolve, 20)");
    JsFuture::from(Promise::new(&mut |resolve, _| {
        let _ = tick.call1(&JsValue::UNDEFINED, &resolve);
    }))
    .await
    .expect("the timer fires");
}

async fn show(visibility: &str) {
    let done = run(&format!("globalThis.__fake.show('{visibility}')"));
    JsFuture::from(Promise::from(done)).await.expect("shown");
    settle().await;
}

fn options(display: bool, idle: bool, sleep: bool) -> WakeLockOptions {
    let mut options = WakeLockOptions::default();
    options.display = display;
    options.idle = idle;
    options.sleep = sleep;
    options
}

#[wasm_bindgen_test]
async fn the_browser_grants_a_real_screen_lock() {
    let lock = WakeLock::new();
    assert_eq!(lock.is_supported().await, Ok(true));
    let guard = lock
        .acquire(&options(true, false, false))
        .await
        .expect("acquired");
    assert_eq!(lock.is_active().await, Ok(true));
    guard.release().expect("released");
    assert_eq!(lock.is_active().await, Ok(false));
}

#[wasm_bindgen_test]
async fn a_held_lock_is_taken_again_when_the_page_shows() {
    run(FAKE);
    let lock = WakeLock::new();
    let guard = lock
        .acquire(&options(true, false, false))
        .await
        .expect("acquired");

    show("hidden").await;
    let hidden = lock.is_active().await;
    show("visible").await;
    let shown = lock.is_active().await;
    let requests = number("globalThis.__fake.requests");

    guard.release().expect("released");
    settle().await;
    let held = number("globalThis.__fake.live.filter((s) => !s.released).length");
    show("hidden").await;
    show("visible").await;
    let after_release = number("globalThis.__fake.requests");
    run(REMOVE_FAKE);

    assert_eq!(hidden, Ok(false));
    assert_eq!(shown, Ok(true));
    assert_eq!(requests, 2);
    assert_eq!(held, 0);
    assert_eq!(after_release, 2);
}

#[wasm_bindgen_test]
async fn sleep_is_refused_and_idle_takes_the_screen_lock() {
    run(FAKE);
    let lock = WakeLock::new();
    let slept = lock
        .acquire(&options(true, false, true))
        .await
        .map(drop)
        .map_err(|error| error.code());
    let after_sleep = number("globalThis.__fake.requests");
    let idled = lock
        .acquire(&options(false, true, false))
        .await
        .map(drop)
        .map_err(|error| error.code());
    let after_idle = number("globalThis.__fake.requests");
    run(REMOVE_FAKE);

    assert_eq!(slept, Err("ERR_WAKE_LOCK_NOT_SUPPORTED"));
    assert_eq!(after_sleep, 0);
    assert_eq!(idled, Ok(()));
    assert_eq!(after_idle, 1);
}

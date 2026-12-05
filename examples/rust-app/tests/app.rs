use std::sync::OnceLock;
use std::time::SystemTime;

use nsh_core::prelude::*;
use nsh_engine::{Clock, EngineConfig, Root};
use nsh_testing::Headless;
use nsh_wake_lock::{FakeBackend, WakeLock};

static FAKE: OnceLock<FakeBackend> = OnceLock::new();

fn fake() -> FakeBackend {
    FAKE.get_or_init(FakeBackend::new).clone()
}

#[component]
pub fn TestApp() -> impl IntoElement {
    rust_app::screen(WakeLock::with_backend(fake()))
}

#[test]
fn acquires_and_releases_with_fake_backend() -> Result<(), String> {
    let backend = fake();
    let config = EngineConfig {
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(Root::of::<TestApp>())
    };
    let mut app = Headless::start(config).map_err(|e| format!("the engine did not start: {e}"))?;
    app.wait_for("idle")?;

    app.press("id:acquire").map_err(|e| e.to_string())?;
    app.wait_for("display lock held")?;
    assert_eq!(backend.acquires(), 1);

    app.press("id:release").map_err(|e| e.to_string())?;
    app.wait_for("display lock released")?;
    assert_eq!(backend.releases(), 1);
    Ok(())
}

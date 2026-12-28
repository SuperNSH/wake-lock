#![cfg(target_os = "windows")]

use std::process::Command;

use nsh_wake_lock::{WakeLock, WakeLockOptions};

fn sections(reason: &str) -> Vec<String> {
    let output = Command::new("powercfg")
        .arg("/requests")
        .output()
        .expect("powercfg runs");
    assert!(
        output.status.success(),
        "powercfg /requests needs an elevated shell: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    let mut section = String::new();
    let mut held = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_suffix(':')
            && name.chars().all(|c| c.is_ascii_uppercase())
        {
            section = name.to_owned();
        } else if line.ends_with(reason) {
            held.push(section.clone());
        }
    }
    held.sort();
    held
}

async fn holds(reason: &str, display: bool, idle: bool, sleep: bool, expected: &[&str]) {
    let mut options = WakeLockOptions::default();
    options.display = display;
    options.idle = idle;
    options.sleep = sleep;
    options.reason = Some(reason.to_owned());
    let guard = WakeLock::new().acquire(&options).await.expect("acquired");
    let mut expected: Vec<&str> = expected.to_vec();
    expected.sort_unstable();
    assert_eq!(sections(reason), expected, "held for {reason}");
    guard.release().expect("released");
    assert_eq!(sections(reason), Vec::<String>::new(), "after {reason}");
}

#[tokio::test]
#[ignore = "asks the running system through powercfg"]
async fn display_also_keeps_the_system_awake() {
    holds("nsh-ci display", true, false, false, &["DISPLAY", "SYSTEM"]).await;
}

#[tokio::test]
#[ignore = "asks the running system through powercfg"]
async fn idle_keeps_the_system_awake() {
    holds("nsh-ci idle", false, true, false, &["SYSTEM"]).await;
}

#[tokio::test]
#[ignore = "asks the running system through powercfg"]
async fn sleep_stops_idle_sleep_and_asks_for_away_mode() {
    holds("nsh-ci sleep", false, false, true, &["AWAYMODE", "SYSTEM"]).await;
}

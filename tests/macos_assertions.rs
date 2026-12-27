#![cfg(target_os = "macos")]

use std::process::Command;

use nsh_wake_lock::{WakeLock, WakeLockOptions};

const DISPLAY: &str = "PreventUserIdleDisplaySleep";
const IDLE: &str = "PreventUserIdleSystemSleep";
const SYSTEM: &str = "PreventSystemSleep";

fn assertions(reason: &str) -> Vec<String> {
    let output = Command::new("pmset")
        .args(["-g", "assertions"])
        .output()
        .expect("pmset runs");
    let text = String::from_utf8_lossy(&output.stdout);
    let marker = format!("named: \"{reason}\"");
    let mut held: Vec<String> = text
        .lines()
        .filter(|line| line.contains(&marker))
        .filter_map(|line| line.split(" named: ").next())
        .filter_map(|before| before.split_whitespace().last())
        .map(str::to_owned)
        .collect();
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
    assert_eq!(assertions(reason), expected, "held for {reason}");
    guard.release().expect("released");
    assert_eq!(assertions(reason), Vec::<String>::new(), "after {reason}");
}

#[tokio::test]
#[ignore = "asks the running system through pmset"]
async fn display_is_listed_by_pmset() {
    holds("nsh-ci display", true, false, false, &[DISPLAY]).await;
}

#[tokio::test]
#[ignore = "asks the running system through pmset"]
async fn idle_is_listed_by_pmset() {
    holds("nsh-ci idle", false, true, false, &[IDLE]).await;
}

#[tokio::test]
#[ignore = "asks the running system through pmset"]
async fn sleep_also_holds_on_battery() {
    holds("nsh-ci sleep", false, false, true, &[SYSTEM, IDLE]).await;
}

#[tokio::test]
#[ignore = "asks the running system through pmset"]
async fn idle_and_sleep_take_each_assertion_once() {
    holds("nsh-ci both", false, true, true, &[SYSTEM, IDLE]).await;
}

#![cfg(target_os = "linux")]

use std::process::Command;

use nsh_wake_lock::{WakeLock, WakeLockOptions};

fn inhibitors() -> String {
    let output = Command::new("systemd-inhibit")
        .args(["--list", "--no-pager"])
        .env("SYSTEMD_COLORS", "0")
        .env("COLUMNS", "400")
        .output()
        .expect("systemd-inhibit runs");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
#[ignore = "takes real logind inhibitors, which needs root"]
fn logind_lists_the_inhibitors_until_release() {
    let mut options = WakeLockOptions::default();
    options.idle = true;
    options.sleep = true;
    options.reason = Some("nsh-ci-reason".to_owned());

    let guard = zbus::block_on(WakeLock::new().acquire(&options)).expect("acquired");
    let held = inhibitors();
    let kinds: Vec<&str> = held
        .lines()
        .filter(|line| line.contains("nsh-ci-reason"))
        .filter_map(|line| {
            line.split_whitespace()
                .find(|word| ["idle", "sleep"].contains(word))
        })
        .collect();
    assert_eq!(kinds.len(), 2, "{held}");
    assert!(
        kinds.contains(&"idle") && kinds.contains(&"sleep"),
        "{held}"
    );

    guard.release().expect("released");
    assert!(!inhibitors().contains("nsh-ci-reason"));
}

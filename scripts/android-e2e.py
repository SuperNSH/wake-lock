#!/usr/bin/env python3
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ElementTree

APP = "dev.supernsh.wakelock.device"
failures = []
steps = 0


def adb(*args, timeout=120):
    return subprocess.run(
        ["adb", *args], capture_output=True, text=True, timeout=timeout, check=False
    ).stdout


def nodes():
    for _ in range(10):
        adb("shell", "uiautomator", "dump", "/sdcard/ui.xml")
        text = adb("shell", "cat", "/sdcard/ui.xml")
        if text.startswith("<?xml"):
            tree = ElementTree.fromstring(text.encode())
            return [node for node in tree.iter("node") if node.get("package") == APP]
        time.sleep(1)
    return []


def labels(node):
    return (node.get("text", ""), node.get("content-desc", ""))


def until(describe, probe, seconds=30):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        found = probe()
        if found:
            return found
        time.sleep(1)
    print("timed out:", describe)
    for node in nodes():
        if any(labels(node)):
            print("  on screen:", labels(node))
    return None


def center(label):
    for node in nodes():
        if label in labels(node):
            left, top, right, bottom = map(int, re.findall(r"\d+", node.get("bounds")))
            return (left + right) // 2, (top + bottom) // 2
    return None


def check(name, passed):
    print("ok  " if passed else "FAIL", name, flush=True)
    if not passed:
        failures.append(name)


def press(action):
    global steps
    steps += 1
    point = until(f"the button {action}", lambda: center(action))
    if point:
        adb("shell", "input", "tap", str(point[0]), str(point[1]))
    return f"{steps} {action}: "


def step(action, result):
    wanted = press(action) + result
    seen = until(wanted, lambda: any(wanted in labels(node) for node in nodes()))
    check(wanted, bool(seen))


def activity():
    prefix = press("activity")

    def answered():
        for node in nodes():
            for label in labels(node):
                if label.startswith(prefix):
                    return label[len(prefix) :]
        return None

    identity = until(prefix, answered) or ""
    return identity if identity.lstrip("-").isdigit() else None


def window():
    block = []
    for line in adb("shell", "dumpsys", "window", "windows").splitlines():
        if re.match(r"\s*Window #\d+", line):
            if block:
                break
            if APP in line and "AppActivity" in line:
                block.append(line)
        elif block:
            block.append(line)
    text = "\n".join(block)
    token = re.search(r"Window\{(\w+)", text)
    hexed = re.search(r"\bfl=#?([0-9a-f]{8})\b", text)
    kept = "KEEP_SCREEN_ON" in text or bool(hexed and int(hexed[1], 16) & 0x80)
    return (token[1] if token else None), kept


def screen_flag(expected, name):
    check(name, bool(until(name, lambda: window()[0] and window()[1] == expected, 15)))


def partial_locks():
    return [
        line.strip()
        for line in adb("shell", "dumpsys", "power").splitlines()
        if "PARTIAL_WAKE_LOCK" in line and "nsh-wake-lock" in line
    ]


def partial(expected, name):
    passed = until(name, lambda: len(partial_locks()) == expected, 15)
    check(name, bool(passed))


adb("install", "-r", sys.argv[1], timeout=900)
adb("logcat", "-c")
adb("shell", "input", "keyevent", "KEYCODE_WAKEUP")
adb("shell", "wm", "dismiss-keyguard")
adb("shell", "monkey", "-p", APP, "-c", "android.intent.category.LAUNCHER", "1")
if not until("the app", lambda: any("0 ready" in labels(node) for node in nodes()), 180):
    print(adb("logcat", "-d", "-t", "400", "-s", "nsh", "AndroidRuntime"))
    sys.exit("the app did not start")

step("supported", "true")
screen_flag(False, "no flag before any lock")

step("display", "held")
screen_flag(True, "a display lock sets the window flag")
step("display", "held")
step("release-first", "ok")
screen_flag(True, "the flag stays while a second display lock is held")
step("release-all", "ok")
screen_flag(False, "the last release clears the flag")

step("idle", "held")
partial(1, "an idle lock holds a partial wake lock")
screen_flag(False, "an idle lock leaves the screen alone")
step("active", "true")
step("release-all", "ok")
partial(0, "release drops the partial wake lock")

step("sleep", "held")
partial(1, "a sleep lock holds a partial wake lock")
step("release-all", "ok")
partial(0, "release drops the sleep wake lock")

step("display", "held")
before = activity()
check("the activity has an identity", before is not None)
step("recreate", "ok")
recreated = until("a new activity", lambda: activity() not in (None, before), 30)
check("the activity was made again", bool(recreated))
screen_flag(True, "the new window is flagged again")
step("screen", "true")
step("release-all", "ok")
screen_flag(False, "release clears the flag on the new window")

step("tag-on", "ok")
screen_flag(True, "enable without setTagBackend sets the flag")
step("tag-off", "ok")
screen_flag(False, "disable clears it")

if failures:
    print(adb("logcat", "-d", "-s", "nsh", "AndroidRuntime"))
    sys.exit(f"{len(failures)} checks failed: {failures}")

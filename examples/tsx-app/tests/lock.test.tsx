import { expect, test } from "nsh/test";
import {
  activateKeepAwakeAsync,
  asWakeLockError,
  MESSAGES,
  setTagBackend,
  WakeLock,
  WakeLockError,
  wakeLockError,
  type WakeLockErrorCode,
} from "nsh-wake-lock";
import { memoryBackend } from "nsh-wake-lock/memory";

async function expectWakeLockError(promise: Promise<unknown>, code: WakeLockErrorCode): Promise<void> {
  let caught: unknown;
  try {
    await promise;
  } catch (error) {
    caught = error;
  }
  expect(caught instanceof WakeLockError).toBe(true);
  expect((caught as WakeLockError).code).toBe(code);
}

test("explicit_release_releases_exactly_once", async () => {
  const backend = memoryBackend();
  const guard = await new WakeLock(backend).acquire({ display: true });
  guard.release();
  guard.release();
  expect(backend.releases()).toBe(1);
  expect(backend.acquires()).toBe(1);
  expect(await backend.isActive()).toBe(false);
});

test("all_false_options_are_invalid_argument", async () => {
  const backend = memoryBackend();
  const lock = new WakeLock(backend);
  for (const options of [{ display: false, idle: false, sleep: false }, {}]) {
    await expectWakeLockError(lock.acquire(options), "ERR_WAKE_LOCK_INVALID_ARGUMENT");
  }
  expect(backend.acquires()).toBe(0);
  expect(backend.lastOptions()).toBeUndefined();
});

test("every_kind_carries_its_stable_code", () => {
  const stable: Array<[WakeLockErrorCode, string]> = [
    ["ERR_WAKE_LOCK_NOT_SUPPORTED", "Wake locks are not supported on this platform or browser."],
    ["ERR_WAKE_LOCK_INVALID_ARGUMENT", "The options do not request any lock: set display, idle or sleep."],
    ["ERR_WAKE_LOCK_NO_ACTIVITY", "There is no window or activity to hold the lock on right now."],
    ["ERR_WAKE_LOCK_BACKGROUNDED", "The app is backgrounded, so the idle-timer change does not apply now."],
    ["ERR_WAKE_LOCK_TIMEOUT", "The platform took too long to answer. Try again."],
    ["ERR_WAKE_LOCK_NOT_ACQUIRED", "That lock is not held: it was released already or never acquired."],
    ["ERR_WAKE_LOCK_BACKEND", "The platform's wake lock service failed."],
  ];
  for (const [code, message] of stable) {
    const error = wakeLockError(code);
    expect(error instanceof WakeLockError).toBe(true);
    expect(error.code).toBe(code);
    expect(error.message).toBe(message);
    expect(MESSAGES[code]).toBe(message);
    expect(asWakeLockError(error)).toBe(error);
  }
  for (const unrecognized of [new Error("boom"), "noise", 42, undefined]) {
    const wrapped = asWakeLockError(unrecognized);
    expect(wrapped instanceof WakeLockError).toBe(true);
    expect(wrapped.code).toBe("ERR_WAKE_LOCK_BACKEND");
    expect(wrapped.message).toBe(MESSAGES.ERR_WAKE_LOCK_BACKEND);
  }
});

test("native_rejections_keep_their_code", () => {
  const codes: WakeLockErrorCode[] = [
    "ERR_WAKE_LOCK_NOT_SUPPORTED",
    "ERR_WAKE_LOCK_INVALID_ARGUMENT",
    "ERR_WAKE_LOCK_NO_ACTIVITY",
    "ERR_WAKE_LOCK_BACKGROUNDED",
    "ERR_WAKE_LOCK_TIMEOUT",
    "ERR_WAKE_LOCK_NOT_ACQUIRED",
    "ERR_WAKE_LOCK_BACKEND",
  ];
  for (const code of codes) {
    expect(asWakeLockError({ code, message: "native" }).code).toBe(code);
  }
  expect(asWakeLockError({ code: "ERR_NSH_HOST_ERROR", message: "ERR_WAKE_LOCK_TIMEOUT: slow" }).code).toBe(
    "ERR_WAKE_LOCK_TIMEOUT",
  );
  expect(asWakeLockError({ code: "ERR_NSH_HOST_ERROR", message: "plain" }).code).toBe("ERR_WAKE_LOCK_BACKEND");
});

test("unsupported_platform_reports_not_supported", async () => {
  const backend = memoryBackend({ supported: false });
  expect(await new WakeLock(backend).isSupported()).toBe(false);
});

test("backgrounded_reports_backgrounded", async () => {
  const backend = memoryBackend({ acquireAnswers: [wakeLockError("ERR_WAKE_LOCK_BACKGROUNDED")] });
  await expectWakeLockError(new WakeLock(backend).acquire({ idle: true }), "ERR_WAKE_LOCK_BACKGROUNDED");
  expect(backend.acquires()).toBe(0);

  const tags = memoryBackend({ acquireAnswers: [wakeLockError("ERR_WAKE_LOCK_BACKGROUNDED")] });
  setTagBackend(tags);
  await expectWakeLockError(activateKeepAwakeAsync("backgrounded-tag"), "ERR_WAKE_LOCK_BACKGROUNDED");
  expect(tags.acquires()).toBe(0);
});

test("missing_activity_reports_no_activity", async () => {
  const backend = memoryBackend({ acquireAnswers: [wakeLockError("ERR_WAKE_LOCK_NO_ACTIVITY")] });
  await expectWakeLockError(new WakeLock(backend).acquire({ display: true }), "ERR_WAKE_LOCK_NO_ACTIVITY");
  expect(backend.acquires()).toBe(0);
});

test("unknown_handle_release_reports_not_acquired", async () => {
  const backend = memoryBackend();
  const handle = await backend.acquire({ display: true });
  backend.release(handle);
  for (const stale of [handle, { id: 999 }]) {
    let caught: unknown;
    try {
      backend.release(stale);
    } catch (error) {
      caught = error;
    }
    expect(caught instanceof WakeLockError).toBe(true);
    expect((caught as WakeLockError).code).toBe("ERR_WAKE_LOCK_NOT_ACQUIRED");
  }
  expect(backend.releases()).toBe(1);
});

test("options_reach_the_backend", async () => {
  const backend = memoryBackend();
  const options = {
    display: true,
    idle: false,
    sleep: true,
    reason: "encoding",
    appName: "NSH Encoder",
    appReverseDomain: "com.nsh.encoder",
  };
  await new WakeLock(backend).acquire(options);
  expect(backend.lastOptions()).toEqual({ ...options });
  expect(backend.acquires()).toBe(1);
});

test("is_active_reports_whether_a_lock_is_held", async () => {
  const backend = memoryBackend();
  const lock = new WakeLock(backend);
  expect(await lock.isActive()).toBe(false);
  const guard = await lock.acquire({ idle: true });
  expect(await lock.isActive()).toBe(true);
  guard.release();
  expect(await lock.isActive()).toBe(false);
});

test("scripted_backend_error_surfaces_with_code", async () => {
  const backend = memoryBackend({
    acquireAnswers: [wakeLockError("ERR_WAKE_LOCK_TIMEOUT"), new Error("plain failure")],
  });
  const lock = new WakeLock(backend);
  await expectWakeLockError(lock.acquire({ display: true }), "ERR_WAKE_LOCK_TIMEOUT");
  await expectWakeLockError(lock.acquire({ display: true }), "ERR_WAKE_LOCK_BACKEND");
  expect(backend.acquires()).toBe(0);
});

test("multiple_locks_coexist_until_each_releases", async () => {
  const backend = memoryBackend();
  const lock = new WakeLock(backend);
  const first = await lock.acquire({ display: true });
  const second = await lock.acquire({ sleep: true });
  expect(backend.acquires()).toBe(2);
  expect(await lock.isActive()).toBe(true);
  first.release();
  expect(backend.releases()).toBe(1);
  expect(await lock.isActive()).toBe(true);
  second.release();
  expect(backend.releases()).toBe(2);
  expect(await lock.isActive()).toBe(false);
});

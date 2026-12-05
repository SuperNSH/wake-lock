import { expect, test } from "nsh/test";
import {
  activateKeepAwakeAsync,
  deactivateKeepAwake,
  disable,
  enable,
  setTagBackend,
  toggle,
  WakeLockError,
} from "nsh-wake-lock";
import { memoryBackend } from "nsh-wake-lock/memory";

test("activate_then_deactivate_per_tag", async () => {
  const backend = memoryBackend();
  setTagBackend(backend);
  await activateKeepAwakeAsync();
  expect(await backend.isActive()).toBe(true);
  await deactivateKeepAwake();
  expect(await backend.isActive()).toBe(false);

  await activateKeepAwakeAsync("audio");
  await activateKeepAwakeAsync("video");
  expect(backend.acquires()).toBe(3);
  expect(await backend.isActive()).toBe(true);
  await deactivateKeepAwake("audio");
  expect(await backend.isActive()).toBe(true);
  await deactivateKeepAwake("video");
  expect(await backend.isActive()).toBe(false);
  expect(backend.releases()).toBe(3);
});

test("reactivating_a_tag_replaces_one_lock", async () => {
  const backend = memoryBackend();
  setTagBackend(backend);
  await activateKeepAwakeAsync("video");
  await activateKeepAwakeAsync("video");
  expect(backend.acquires()).toBe(2);
  expect(backend.releases()).toBe(1);
  expect(await backend.isActive()).toBe(true);
  await deactivateKeepAwake("video");
  expect(backend.releases()).toBe(2);
  expect(await backend.isActive()).toBe(false);
});

test("deactivate_of_unknown_tag_reports_not_acquired", async () => {
  const backend = memoryBackend();
  setTagBackend(backend);
  let caught: unknown;
  try {
    await deactivateKeepAwake("never-activated");
  } catch (error) {
    caught = error;
  }
  expect(caught instanceof WakeLockError).toBe(true);
  expect((caught as WakeLockError).code).toBe("ERR_WAKE_LOCK_NOT_ACQUIRED");
  expect(backend.releases()).toBe(0);
});

test("enable_disable_and_toggle_are_idempotent", async () => {
  const backend = memoryBackend();
  setTagBackend(backend);
  await enable();
  await enable();
  expect(backend.acquires()).toBe(1);
  expect(await backend.isActive()).toBe(true);
  await disable();
  await disable();
  expect(backend.releases()).toBe(1);
  expect(await backend.isActive()).toBe(false);
  await toggle(true);
  await toggle(true);
  expect(backend.acquires()).toBe(2);
  await toggle(false);
  await toggle(false);
  expect(backend.releases()).toBe(2);
  expect(await backend.isActive()).toBe(false);
});

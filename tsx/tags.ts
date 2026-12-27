import type { WakeLockBackend } from "./backend";
import { asWakeLockError, wakeLockError } from "./errors";
import { WakeLock, WakeLockGuard } from "./lock";
import { rustBackend } from "./rust";

export const ExpoKeepAwakeTag = "ExpoKeepAwakeDefaultTag";

let chosen: WakeLockBackend | null = null;
const taggedLocks = new Map<string, WakeLockGuard>();
// Same-tag activates and deactivates queue here: a slow acquire is never orphaned and a
// concurrent deactivate sees the landed guard instead of a timing-dependent map state.
const tagQueue = new Map<string, Promise<void>>();
let moduleLock: WakeLockGuard | null = null;
// Concurrent toggle() calls queue here so two enable()s cannot leak the first guard.
let moduleQueue: Promise<void> | null = null;

function backend(): WakeLockBackend {
  chosen ??= rustBackend();
  return chosen;
}

/** Swaps the backend used by every function in this module; call it before acquiring. */
export function setTagBackend(next: WakeLockBackend): void {
  chosen = next;
}

export function isAvailableAsync(): Promise<boolean> {
  return backend().isSupported();
}

export async function activateKeepAwakeAsync(tag: string = ExpoKeepAwakeTag): Promise<void> {
  const run = (tagQueue.get(tag) ?? Promise.resolve())
    .catch(() => undefined)
    .then(() => acquireTag(tag));
  tagQueue.set(tag, run);
  try {
    await run;
  } finally {
    if (tagQueue.get(tag) === run) tagQueue.delete(tag);
  }
}

async function acquireTag(tag: string): Promise<void> {
  const previous = taggedLocks.get(tag);
  taggedLocks.delete(tag);
  previous?.release();
  try {
    const guard = await new WakeLock(backend()).acquire({ display: true });
    taggedLocks.set(tag, guard);
  } catch (error) {
    throw asWakeLockError(error);
  }
}

/** Unknown tags reject with ERR_WAKE_LOCK_NOT_ACQUIRED instead of expo's console.warn (see docs/parity.md). */
export async function deactivateKeepAwake(tag: string = ExpoKeepAwakeTag): Promise<void> {
  const run = (tagQueue.get(tag) ?? Promise.resolve())
    .catch(() => undefined)
    .then(() => releaseTag(tag));
  tagQueue.set(tag, run);
  try {
    await run;
  } finally {
    if (tagQueue.get(tag) === run) tagQueue.delete(tag);
  }
}

function releaseTag(tag: string): void {
  const guard = taggedLocks.get(tag);
  if (guard === undefined) throw wakeLockError("ERR_WAKE_LOCK_NOT_ACQUIRED");
  taggedLocks.delete(tag);
  guard.release();
}

/** wakelock_plus parity: one module-level lock; enable and disable are idempotent. */
export async function toggle(enable: boolean): Promise<void> {
  const run = (moduleQueue ?? Promise.resolve())
    .catch(() => undefined)
    .then(() => setModuleLock(enable));
  moduleQueue = run;
  try {
    await run;
  } finally {
    if (moduleQueue === run) moduleQueue = null;
  }
}

async function setModuleLock(enable: boolean): Promise<void> {
  if (!enable) {
    const held = moduleLock;
    moduleLock = null;
    held?.release();
    return;
  }
  if (moduleLock !== null && (await backend().isActive())) return;
  const lost = moduleLock;
  try {
    moduleLock = await new WakeLock(backend()).acquire({ display: true });
  } catch (error) {
    throw asWakeLockError(error);
  }
  lost?.release();
}

export function enable(): Promise<void> {
  return toggle(true);
}

export function disable(): Promise<void> {
  return toggle(false);
}

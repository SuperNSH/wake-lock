import type { LockHandle, WakeLockBackend } from "./backend";
import { asWakeLockError, wakeLockError } from "./errors";
import type { WakeLockOptions } from "./options";

const REQUEST_TIMEOUT_MS = 10_000;

/** Minimal sentinel shape; lib.dom's WakeLockSentinel is not on every TS lib version we support. */
interface SentinelLike {
  release(): Promise<void>;
  readonly released: boolean;
}

interface WakeLockLike {
  request(type: "screen"): Promise<SentinelLike>;
}

interface PageLike {
  readonly visibilityState: string;
  addEventListener(type: "visibilitychange", listener: () => void): void;
  removeEventListener(type: "visibilitychange", listener: () => void): void;
}

interface Held {
  sentinel: SentinelLike;
  renewing: boolean;
}

function wakeLockApi(): WakeLockLike | undefined {
  const scope = globalThis as { navigator?: { wakeLock?: WakeLockLike } };
  return scope.navigator?.wakeLock;
}

function discard(sentinel: SentinelLike): void {
  if (!sentinel.released) void sentinel.release().catch(() => undefined);
}

function requestScreen(api: WakeLockLike): Promise<SentinelLike> {
  return new Promise((resolve, reject) => {
    let timedOut = false;
    const timer = setTimeout(() => {
      timedOut = true;
      reject(wakeLockError("ERR_WAKE_LOCK_TIMEOUT"));
    }, REQUEST_TIMEOUT_MS);
    api.request("screen").then(
      (sentinel) => {
        if (timedOut) return discard(sentinel);
        clearTimeout(timer);
        resolve(sentinel);
      },
      (error: unknown) => {
        clearTimeout(timer);
        reject(error);
      },
    );
  });
}

/** Web Screen Wake Lock backend. The screen lock also serves idle; the web cannot block sleep. */
export function webBackend(): WakeLockBackend {
  const locks = new Map<number, Held>();
  let nextId = 1;
  let page: PageLike | undefined;

  async function renew(id: number, lock: Held): Promise<void> {
    const api = wakeLockApi();
    if (api === undefined || lock.renewing) return;
    lock.renewing = true;
    try {
      const sentinel = await requestScreen(api);
      if (locks.get(id) === lock) lock.sentinel = sentinel;
      else discard(sentinel);
    } catch {
      return;
    } finally {
      lock.renewing = false;
    }
  }

  function renewLost(): void {
    if (page?.visibilityState !== "visible") return;
    for (const [id, lock] of locks) {
      if (lock.sentinel.released) void renew(id, lock);
    }
  }

  function watch(): void {
    if (page !== undefined) return;
    page = (globalThis as { document?: PageLike }).document;
    page?.addEventListener("visibilitychange", renewLost);
  }

  function unwatch(): void {
    if (locks.size > 0) return;
    page?.removeEventListener("visibilitychange", renewLost);
    page = undefined;
  }

  return {
    async isSupported(): Promise<boolean> {
      return wakeLockApi() !== undefined;
    },

    async acquire(options: WakeLockOptions): Promise<LockHandle> {
      const api = wakeLockApi();
      if (api === undefined || options.sleep || !(options.display || options.idle)) {
        throw wakeLockError("ERR_WAKE_LOCK_NOT_SUPPORTED");
      }
      try {
        const sentinel = await requestScreen(api);
        const handle: LockHandle = { id: nextId++ };
        locks.set(handle.id, { sentinel, renewing: false });
        watch();
        return handle;
      } catch (error) {
        throw asWakeLockError(error);
      }
    },

    release(handle: LockHandle): void {
      const lock = locks.get(handle.id);
      if (lock === undefined) throw wakeLockError("ERR_WAKE_LOCK_NOT_ACQUIRED");
      locks.delete(handle.id);
      unwatch();
      discard(lock.sentinel);
    },

    async isActive(): Promise<boolean> {
      for (const lock of locks.values()) {
        if (!lock.sentinel.released) return true;
      }
      return false;
    },
  };
}

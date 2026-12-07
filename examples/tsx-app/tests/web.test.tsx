import { expect, test } from "nsh/test";
import { isAvailableAsync, setTagBackend, webBackend } from "nsh-wake-lock";

async function withNavigator(value: unknown, run: () => Promise<void>): Promise<void> {
  const scope = globalThis as Record<string, unknown>;
  const hadOwn = Object.prototype.hasOwnProperty.call(scope, "navigator");
  const previous = scope.navigator;
  if (value === undefined) {
    delete scope.navigator;
  } else {
    scope.navigator = value;
  }
  try {
    await run();
  } finally {
    if (hadOwn) {
      scope.navigator = previous;
    } else {
      delete scope.navigator;
    }
  }
}

test("is_available_async_reports_false_without_navigator_wake_lock", async () => {
  setTagBackend(webBackend());
  await withNavigator(undefined, async () => {
    expect(await isAvailableAsync()).toBe(false);
    expect(await webBackend().isSupported()).toBe(false);
  });
});

test("web_sentinel_release_flips_is_active", async () => {
  const sentinel = {
    released: false,
    releaseCalls: 0,
    async release(): Promise<void> {
      sentinel.releaseCalls += 1;
      sentinel.released = true;
    },
  };
  await withNavigator({ wakeLock: { request: async () => sentinel } }, async () => {
    const backend = webBackend();
    const handle = await backend.acquire({ display: true });
    expect(await backend.isActive()).toBe(true);

    // The browser revokes the lock (page hidden); tsx/web.ts observes it via `released`.
    sentinel.released = true;
    expect(await backend.isActive()).toBe(false);
    expect(sentinel.releaseCalls).toBe(0);

    // The bridge skips sentinel.release() for an already-released lock: no double release.
    backend.release(handle);
    expect(sentinel.releaseCalls).toBe(0);
  });
});

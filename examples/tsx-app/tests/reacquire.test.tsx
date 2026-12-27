import { expect, test } from "nsh/test";
import {
  disable,
  enable,
  setTagBackend,
  WakeLock,
  WakeLockError,
  wakeLockError,
  webBackend,
} from "nsh-wake-lock";
import { memoryBackend } from "nsh-wake-lock/memory";

interface Sentinel {
  released: boolean;
  release(): Promise<void>;
}

function fakeBrowser() {
  const listeners = new Set<() => void>();
  const sentinels: Sentinel[] = [];
  const page = {
    visibilityState: "visible",
    addEventListener(type: string, listener: () => void) {
      if (type === "visibilitychange") listeners.add(listener);
    },
    removeEventListener(type: string, listener: () => void) {
      if (type === "visibilitychange") listeners.delete(listener);
    },
  };
  function grant(): Sentinel {
    const sentinel = {
      released: false,
      async release() {
        sentinel.released = true;
      },
    };
    sentinels.push(sentinel);
    return sentinel;
  }
  return {
    page,
    sentinels,
    grant,
    listeners,
    navigator: { wakeLock: { request: async () => grant() } },
    async show(state: "visible" | "hidden") {
      page.visibilityState = state;
      if (state === "hidden") for (const sentinel of sentinels) await sentinel.release();
      for (const listener of [...listeners]) listener();
      await settle();
    },
    held() {
      return sentinels.filter((sentinel) => !sentinel.released).length;
    },
  };
}

async function settle(): Promise<void> {
  for (let turn = 0; turn < 20; turn += 1) await Promise.resolve();
}

async function withGlobals(values: Record<string, unknown>, run: () => Promise<void>): Promise<void> {
  const scope = globalThis as Record<string, unknown>;
  const saved = Object.keys(values).map((name) => ({
    name,
    own: Object.prototype.hasOwnProperty.call(scope, name),
    value: scope[name],
  }));
  for (const [name, value] of Object.entries(values)) scope[name] = value;
  try {
    await run();
  } finally {
    for (const { name, own, value } of saved) {
      if (own) scope[name] = value;
      else delete scope[name];
    }
  }
}

async function code(promise: Promise<unknown>): Promise<string> {
  try {
    await promise;
    return "ok";
  } catch (error) {
    return error instanceof WakeLockError ? error.code : "not a WakeLockError";
  }
}

test("a_held_lock_is_taken_again_when_the_page_shows", async () => {
  const browser = fakeBrowser();
  await withGlobals({ navigator: browser.navigator, document: browser.page }, async () => {
    const lock = new WakeLock(webBackend());
    const guard = await lock.acquire({ display: true });

    await browser.show("hidden");
    expect(await lock.isActive()).toBe(false);
    await browser.show("visible");
    expect(await lock.isActive()).toBe(true);
    expect(browser.sentinels.length).toBe(2);

    guard.release();
    await settle();
    expect(browser.held()).toBe(0);
    expect(browser.listeners.size).toBe(0);
  });
});

test("enable_takes_a_lock_the_browser_dropped", async () => {
  const browser = fakeBrowser();
  await withGlobals({ navigator: browser.navigator, document: browser.page }, async () => {
    setTagBackend(webBackend());
    await enable();
    await browser.sentinels[0]!.release();
    await enable();
    expect(browser.sentinels.length).toBe(2);
    expect(browser.held()).toBe(1);
    await disable();
    await settle();
    expect(browser.held()).toBe(0);
  });
});

test("a_failed_disable_does_not_leave_enable_stuck", async () => {
  const backend = memoryBackend({ releaseFailures: [wakeLockError("ERR_WAKE_LOCK_BACKEND")] });
  setTagBackend(backend);
  await enable();
  expect(await code(disable())).toBe("ERR_WAKE_LOCK_BACKEND");
  await enable();
  expect(backend.acquires()).toBe(2);
  await disable();
});

test("a_request_that_never_settles_times_out_and_is_released_when_it_arrives", async () => {
  const browser = fakeBrowser();
  const timers: Array<() => void> = [];
  const realTimeout = setTimeout;
  let arrive: (sentinel: Sentinel) => void = () => undefined;
  const navigator = {
    wakeLock: {
      request: () =>
        new Promise<Sentinel>((resolve) => {
          arrive = resolve;
        }),
    },
  };
  const fakeTimeout = (callback: () => void) => {
    timers.push(callback);
    return timers.length;
  };
  await withGlobals({ navigator, document: browser.page, setTimeout: fakeTimeout }, async () => {
    const outcome = code(webBackend().acquire({ display: true }));
    await settle();
    for (const timer of timers.splice(0)) timer();
    const hung = new Promise<string>((resolve) => realTimeout(() => resolve("hung"), 500));
    expect(await Promise.race([outcome, hung])).toBe("ERR_WAKE_LOCK_TIMEOUT");
    arrive(browser.grant());
    await settle();
    expect(browser.held()).toBe(0);
  });
});

test("idle_takes_the_screen_lock_and_sleep_is_refused", async () => {
  const browser = fakeBrowser();
  await withGlobals({ navigator: browser.navigator, document: browser.page }, async () => {
    const backend = webBackend();
    expect(await code(backend.acquire({ display: true, sleep: true }))).toBe("ERR_WAKE_LOCK_NOT_SUPPORTED");
    expect(browser.sentinels.length).toBe(0);
    const handle = await backend.acquire({ idle: true });
    expect(browser.held()).toBe(1);
    backend.release(handle);
  });
});

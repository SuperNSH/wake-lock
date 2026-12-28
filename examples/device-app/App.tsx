import { mount, signal, Text, View } from "nsh";
import {
  asWakeLockError,
  disable,
  enable,
  WakeLock,
  webBackend,
  type WakeLockGuard,
  type WakeLockOptions,
} from "nsh-wake-lock";
import { rustBackend } from "nsh-wake-lock/rust";
import { Probe } from "wake-probe";

const lock = new WakeLock(rustBackend());
const web = new WakeLock(webBackend());
const probe = new Probe();
const guards: WakeLockGuard[] = [];
const status = signal("0 ready");
let steps = 0;

function hold(from: WakeLock, options: WakeLockOptions) {
  return async () => {
    guards.push(await from.acquire(options));
    return "held";
  };
}

async function done(work: Promise<unknown> | void): Promise<string> {
  await work;
  return "ok";
}

const actions: Array<[string, () => Promise<string>]> = [
  ["supported", async () => String(await lock.isSupported())],
  ["display", hold(lock, { display: true })],
  ["idle", hold(lock, { idle: true })],
  ["sleep", hold(lock, { sleep: true })],
  ["web-display", hold(web, { display: true })],
  ["web-idle", hold(web, { idle: true })],
  ["web-sleep", hold(web, { sleep: true })],
  ["release-first", () => done(guards.shift()?.release())],
  [
    "release-all",
    () => {
      for (const guard of guards.splice(0)) guard.release();
      return done();
    },
  ],
  ["active", async () => String(await lock.isActive())],
  ["tag-on", () => done(enable())],
  ["tag-off", () => done(disable())],
  ["screen", async () => String(await probe.screenKeptOn())],
  ["take-timer", () => done(probe.setScreenKeptOn(true))],
  ["give-timer", () => done(probe.setScreenKeptOn(false))],
  ["recreate", () => done(probe.recreateActivity())],
  ["activity", async () => String(await probe.activityIdentity())],
];

function press(label: string, run: () => Promise<string>) {
  return () => {
    run()
      .catch((error: unknown) => asWakeLockError(error).code)
      .then((result) => {
        steps += 1;
        status.set(`${steps} ${label}: ${result}`);
      });
  };
}

function App() {
  return (
    <View class="flex-1 gap-2 p-4">
      <Text testID="status" class="text-foreground">{status()}</Text>
      <View class="flex-row flex-wrap gap-2">
        {actions.map(([label, run]) => (
          <Text testID={label} role="button" onPress={press(label, run)} class="rounded-(--radius) bg-muted px-3 py-2">
            {label}
          </Text>
        ))}
      </View>
    </View>
  );
}

mount(App);

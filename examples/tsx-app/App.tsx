import { mount, signal, Text, View } from "nsh";
import { asWakeLockError, WakeLock, type WakeLockGuard } from "nsh-wake-lock";
import { memoryBackend } from "nsh-wake-lock/memory";

const lock = new WakeLock(memoryBackend());
const status = signal("idle");
let guard: WakeLockGuard | null = null;

function acquire() {
  lock.acquire({ display: true }).then(
    (held) => {
      guard = held;
      status.set("display lock held");
    },
    (error: unknown) => status.set(asWakeLockError(error).code),
  );
}

function release() {
  if (guard === null) {
    status.set("no lock held");
    return;
  }
  guard.release();
  guard = null;
  status.set("display lock released");
}

function App() {
  return (
    <View class="flex-1 gap-3 p-4">
      <Text testID="title" class="text-foreground">nsh-wake-lock</Text>
      <Text testID="status" class="text-foreground">{status()}</Text>
      <Text testID="acquire" role="button" onPress={acquire} class="rounded-(--radius) bg-muted px-3 py-2">
        Acquire
      </Text>
      <Text testID="release" role="button" onPress={release} class="rounded-(--radius) bg-muted px-3 py-2">
        Release
      </Text>
    </View>
  );
}

mount(App);

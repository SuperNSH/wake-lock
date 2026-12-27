import { signal, Text, View } from "nsh";
import { WakeLock, type WakeLockGuard } from "nsh-wake-lock";
import { rustBackend } from "nsh-wake-lock/rust";

const lock = new WakeLock(rustBackend());
const guard = signal<WakeLockGuard | null>(null);

async function toggle(): Promise<void> {
  const held = guard();
  if (held) {
    held.release();
    guard.set(null);
  } else {
    guard.set(await lock.acquire({ display: true, reason: "Playing video" }));
  }
}

export function Player() {
  return (
    <View class="flex-1 p-4">
      <Text role="button" onPress={toggle}>{guard() ? "Allow sleep" : "Keep screen on"}</Text>
    </View>
  );
}

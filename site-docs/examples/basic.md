---
title: Keep Screen On Button
summary: A screen with one button that holds and releases a display lock.
---

## Complete screen

The button acquires a display lock, then releases it on the next press. Errors show their code.

```tsx
import { mount, signal, Text, View } from "nsh";
import { asWakeLockError, WakeLock, type WakeLockGuard } from "nsh-wake-lock";
import { rustBackend } from "nsh-wake-lock/rust";

const lock = new WakeLock(rustBackend());
const guard = signal<WakeLockGuard | null>(null);
const status = signal("Screen may sleep");

async function toggle(): Promise<void> {
  try {
    const held = guard();
    if (held) {
      held.release();
      guard.set(null);
      status.set("Screen may sleep");
    } else {
      guard.set(await lock.acquire({ display: true, reason: "Demo" }));
      status.set("Screen stays on");
    }
  } catch (error) {
    status.set(asWakeLockError(error).code);
  }
}

function App() {
  return (
    <View class="flex-1 gap-3 p-4">
      <Text class="text-foreground">{status()}</Text>
      <Text role="button" onPress={toggle}>Toggle</Text>
    </View>
  );
}

mount(App);
```

The repository has a fuller [TSX demo](https://github.com/SuperNSH/wake-lock/blob/master/examples/demo/App.tsx) and a [Rust app](https://github.com/SuperNSH/wake-lock/blob/master/examples/rust-app/src/lib.rs).

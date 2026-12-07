import { NativeWakeLock, type NativeWakeLockOptions } from "nsh-wake-lock/native";
import type { LockHandle, WakeLockBackend } from "./backend";
import { asWakeLockError } from "./errors";
import type { WakeLockOptions } from "./options";

export function rustBackend(): WakeLockBackend {
  return new RustBackend();
}

function nativeOptions(options: WakeLockOptions): NativeWakeLockOptions {
  const result: NativeWakeLockOptions = {
    display: options.display ?? false,
    idle: options.idle ?? false,
    sleep: options.sleep ?? false,
  };
  if (options.reason !== undefined) result.reason = options.reason;
  if (options.appName !== undefined) result.appName = options.appName;
  if (options.appReverseDomain !== undefined) result.appReverseDomain = options.appReverseDomain;
  return result;
}

class RustBackend implements WakeLockBackend {
  private readonly native = new NativeWakeLock();

  isSupported(): Promise<boolean> {
    return this.settle(() => this.native.isSupported());
  }

  acquire(options: WakeLockOptions): Promise<LockHandle> {
    return this.settle(async () => ({ id: await this.native.acquire(nativeOptions(options)) }));
  }

  release(handle: LockHandle): void {
    try {
      this.native.release(handle.id);
    } catch (error) {
      throw asWakeLockError(error);
    }
  }

  isActive(): Promise<boolean> {
    return this.settle(() => this.native.isActive());
  }

  private async settle<T>(operation: () => Promise<T>): Promise<T> {
    try {
      return await operation();
    } catch (error) {
      throw asWakeLockError(error);
    }
  }
}

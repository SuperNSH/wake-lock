#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(cargo metadata --no-deps --format-version 1 | jq -er '.packages[] | select(.name == "nsh-wake-lock") | .version')
package=$PWD/target/package/nsh-wake-lock-$version
if [ ! -d "$package" ]; then
  [ -f "$package.crate" ] || { echo "missing $package.crate; run scripts/publish-crates.sh verify first" >&2; exit 1; }
  tar xzf "$package.crate" -C target/package
fi

app=$(mktemp -d)
trap 'rm -rf "$app"' EXIT
cd "$app"
echo '{ "name": "consumer", "id": "dev.supernsh.consumer", "entry": "App.tsx" }' > nsh.json
cat > App.tsx <<'TSX'
import { mount, Text } from "nsh";
import { WakeLock } from "nsh-wake-lock";
import { memoryBackend } from "nsh-wake-lock/memory";
import { rustBackend } from "nsh-wake-lock/rust";

const lock = new WakeLock(memoryBackend());
const label = `${typeof lock.acquire}:${typeof rustBackend}`;

mount(() => <Text>{label}</Text>);
TSX
nsh init .
nsh add --path "$package"
nsh check
grep -q 'acquire(options?: NativeWakeLockOptions | null): Promise<number>' .nsh/types/nsh-wake-lock/native.d.ts
grep -q 'release(id: number): void' .nsh/types/nsh-wake-lock/native.d.ts
nsh build
sed -i.bak 's/rustBackend/rustBackendd/g' App.tsx
if nsh check > check.log 2>&1; then echo "nsh check accepted a misspelled import" >&2; exit 1; fi
grep -q "rustBackendd" check.log

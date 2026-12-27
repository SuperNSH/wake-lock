import { test } from "nsh/test";
import { start } from "./steps";

async function fresh() {
  const step = await start();
  await step("release-all", "ok");
  await step("give-timer", "ok");
  return step;
}

test("idle disables the idle timer", async () => {
  const step = await fresh();
  await step("supported", "true");
  await step("idle", "held");
  await step("screen", "true");
  await step("active", "true");
  await step("release-all", "ok");
  await step("screen", "false");
  await step("active", "false");
});

test("display disables the idle timer", async () => {
  const step = await fresh();
  await step("display", "held");
  await step("screen", "true");
  await step("release-all", "ok");
  await step("screen", "false");
});

test("sleep is refused", async () => {
  const step = await fresh();
  await step("sleep", "ERR_WAKE_LOCK_NOT_SUPPORTED");
  await step("active", "false");
});

test("is_active counts this library's locks, not the idle timer", async () => {
  const step = await fresh();
  await step("take-timer", "ok");
  await step("active", "false");
  await step("give-timer", "ok");
});

test("the tag helpers use the native backend without being told", async () => {
  const step = await fresh();
  await step("tag-on", "ok");
  await step("screen", "true");
  await step("tag-off", "ok");
  await step("screen", "false");
});

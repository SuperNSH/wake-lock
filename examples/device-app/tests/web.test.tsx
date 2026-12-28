import { test } from "nsh/test";
import { start } from "./steps";

async function fresh() {
  const step = await start();
  await step("release-all", "ok");
  return step;
}

test("the Rust bridge holds a screen lock in the browser", async () => {
  const step = await fresh();
  await step("supported", "true");
  await step("display", "held");
  await step("active", "true");
  await step("release-all", "ok");
  await step("active", "false");
  await step("idle", "held");
  await step("release-all", "ok");
  await step("sleep", "ERR_WAKE_LOCK_NOT_SUPPORTED");
});

test("the web backend holds a screen lock in the app's realm", async () => {
  const step = await fresh();
  await step("web-display", "held");
  await step("release-all", "ok");
  await step("web-idle", "held");
  await step("release-all", "ok");
  await step("web-sleep", "ERR_WAKE_LOCK_NOT_SUPPORTED");
});

test("the tag helpers need no backend on the web", async () => {
  const step = await fresh();
  await step("tag-on", "ok");
  await step("active", "true");
  await step("tag-off", "ok");
  await step("active", "false");
});

import { test } from "nsh/test";
import { start } from "./steps";

test("the native backend holds and releases a lock", async () => {
  const step = await start();
  await step("release-all", "ok");
  await step("supported", "true");
  await step("display", "held");
  await step("active", "true");
  await step("release-all", "ok");
  await step("active", "false");
});

test("the tag helpers use the native backend without being told", async () => {
  const step = await start();
  await step("release-all", "ok");
  await step("tag-on", "ok");
  await step("active", "true");
  await step("tag-off", "ok");
  await step("active", "false");
});

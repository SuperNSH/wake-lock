import { open, test } from "nsh/test";

test("the screen holds and releases a display lock on the memory backend", async () => {
  const app = await open("../App.tsx", { clock: {} });
  await app.waitFor("text:nsh-wake-lock");
  await app.press("id:acquire");
  await app.waitFor("text:display lock held");
  await app.press("id:release");
  await app.waitFor("text:display lock released");
});

import { open } from "nsh/test";

export async function start() {
  const app = await open("../App.tsx", { clock: {} });
  await app.waitFor("text:0 ready");
  let steps = 0;
  return async (action: string, result: string) => {
    steps += 1;
    await app.press(`id:${action}`);
    await app.waitFor(`text:${steps} ${action}: ${result}`);
  };
}

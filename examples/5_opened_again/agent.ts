/** The program is killed while a tool runs, and opened again. */
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { Kernel, ToolCall, type Message } from "@kohaku-lab/karyo";
import { FileStorage } from "@kohaku-lab/karyo/node"; // in a page: PageStorage, from "@kohaku-lab/karyo/page"

const digs = Promise.withResolvers<void>();

async function* model(messages: Message[]) {
  if (messages.at(-1)?.role === "user") yield new ToolCall("a", "dig", {});
  else yield "Shall I dig again?";
}

async function dig(signal: AbortSignal) {
  digs.resolve();
  await sleep(3_600_000, undefined, { signal });
  return "a hole";
}

async function run(kernel: Kernel) {
  for await (const want of kernel) {
    switch (want.type) {
      case "ask_model":
        want.start(() => model(want.messages));
        break;
      case "may_call":
        want.run();
        break;
      case "call_tool":
        want.start((signal) => dig(signal));
        break;
    }
  }
}

const file = join(await mkdtemp(join(tmpdir(), "karyo-")), "garden");

// With retry it asks again after a dropped connection.
let kernel = await Kernel.open({ storage: new FileStorage(file), retry: true });
let loop = run(kernel);
kernel.put("Dig a hole.");
await digs.promise;
kernel.kill(); // as the end of the program would
await loop;

kernel = await Kernel.open({ storage: new FileStorage(file), retry: true });
loop = run(kernel);
await kernel.allDone(); // it goes on by itself, for the turn had not ended
for (const one of kernel.line) console.log(`${one.role}: ${one.content ?? one.calls?.[0]?.name}`);
await kernel.close();
await loop;

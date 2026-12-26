/** Somebody speaks while a tool runs, and somebody stops the next one. */
import { setTimeout as sleep } from "node:timers/promises";

import { Kernel, ToolCall, type Message } from "@kohaku-lab/karyo";

const digs = Promise.withResolvers<void>();
const mayEnd = Promise.withResolvers<void>();
const searches = Promise.withResolvers<void>();

async function* model(messages: Message[]) {
  const last = messages.at(-1)!;
  if (last.call_id !== undefined) {
    // Nobody has said this: a call has ended in the background, and comes as the user's too.
    yield "The pond is there.";
    return;
  }
  switch (last.content) {
    case "Dig a pond.":
      yield new ToolCall("a", "dig", {});
      break;
    case "Are you there?":
      yield "Yes. I am still digging.";
      break;
    case "Look through every file.":
      yield new ToolCall("b", "search", {});
      break;
  }
}

const tools: Record<string, (args: any, signal: AbortSignal) => Promise<string>> = {
  async dig() {
    digs.resolve();
    await mayEnd.promise;
    return "A pond, two metres deep.";
  },
  async search(_, signal) {
    searches.resolve();
    await sleep(3_600_000, undefined, { signal }); // a stop aborts it, as it would a fetch
    return "found";
  },
};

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
        want.start((signal) => tools[want.name]!(want.args, signal));
        break;
    }
  }
}

const kernel = await Kernel.open();
const loop = run(kernel);

kernel.put("Dig a pond.");
await digs.promise;
await kernel.put("Are you there?"); // answered while the tool digs
console.log(kernel.lastAnswer);
mayEnd.resolve();
await kernel.allDone();
console.log(kernel.lastAnswer);

const turn = kernel.put("Look through every file.");
await searches.promise;
kernel.stop(); // the turn; stopAll() ends what runs in the background too
console.log("the turn:", await turn);
await kernel.allDone();
console.log(kernel.line.at(-1)?.content); // no call is left without an answer
await kernel.close();
await loop;

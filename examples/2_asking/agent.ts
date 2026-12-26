/** One call is refused by a rule, and one waits for the user. */
import { setTimeout as sleep } from "node:timers/promises";

import { Kernel, ToolCall, type MayCall, type Message, type Tools } from "@kohaku-lab/karyo";

async function* model(messages: Message[]) {
  if (messages.at(-1)?.role === "user") {
    yield "I tidy up. ";
    yield new ToolCall("a", "delete", { it: "shed" });
    yield new ToolCall("b", "water", { it: "fern" });
  } else {
    yield "The fern has water, and the shed stays.";
  }
}

const tools: Tools = {
  water: async ({ it }) => `The ${it} has a litre.`,
};

/** Until it is decided, a new message waits too. To talk on meanwhile, ask inside the tool. */
async function askTheUser(want: MayCall) {
  console.log(`May I ${want.name} the ${want.args.it}?`);
  await sleep(10); // the user thinks
  console.log("Yes.");
  want.run();
}

async function run(kernel: Kernel) {
  for await (const want of kernel) {
    switch (want.type) {
      case "ask_model":
        want.start(() => model(want.messages));
        break;
      case "may_call":
        if (want.name === "delete") want.refuse("Nothing is deleted here.");
        else want.start(() => askTheUser(want)); // only this call waits, not the program
        break;
      case "call_tool":
        want.start(tools);
        break;
      case "turn_over":
        return;
    }
  }
}

const kernel = await Kernel.open();
kernel.put("Tidy up the garden.");
await run(kernel);
for (const one of kernel.line) console.log(`${one.role}: ${one.content}`);

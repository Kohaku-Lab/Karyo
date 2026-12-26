/** Three calls at once, two of them in order. */
import { setTimeout as sleep } from "node:timers/promises";

import { Kernel, ToolCall, type Message } from "@kohaku-lab/karyo";

async function* model(messages: Message[]) {
  if (messages.at(-1)?.role === "user") {
    yield new ToolCall("a", "water", { it: "fern" });
    yield new ToolCall("b", "water", { it: "moss" });
    yield new ToolCall("c", "look", { it: "door" });
  } else {
    yield "Both have water, and the door is shut.";
  }
}

const tools: Record<string, (args: any) => Promise<string>> = {
  async water({ it }) {
    console.log(`water ${it} begins`);
    await sleep(50);
    console.log(`water ${it} ends`);
    return "done";
  },
  async look({ it }) {
    await sleep(10);
    console.log(`look ${it}`);
    return "shut";
  },
};

async function run(kernel: Kernel) {
  for await (const want of kernel) {
    switch (want.type) {
      case "ask_model":
        want.start(() => model(want.messages));
        break;
      case "may_call":
        want.run({ ordered: want.name === "water" });
        break;
      case "call_tool":
        want.start(() => tools[want.name]!(want.args));
        break;
      case "turn_over":
        return;
    }
  }
}

const kernel = await Kernel.open();
kernel.put("Water them, and look at the door.");
await run(kernel);
console.log(kernel.line.at(-1)?.content);

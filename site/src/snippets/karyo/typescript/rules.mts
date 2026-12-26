import { setTimeout as sleep } from "node:timers/promises";
import { Kernel, ToolCall } from "@kohaku-lab/karyo";
import type { MayCall, Message } from "@kohaku-lab/karyo";

const answers = [
  [
    new ToolCall("a", "bash", { line: "rm -r fern" }),
    new ToolCall("b", "search", { words: "shade" }),
  ],
  ["never reached"],
];
async function* model(_: Message[]) {
  yield* answers.shift()!;
}
const tools = {
  search: async ({ words, limit }: any) => `${limit} pages about ${words}`,
};
const today = () => "It is Sunday.";
let money = 1;

async function askTheUser(want: MayCall) {
  await sleep(1); // until they have answered
  want.refuse("The user does not want that.");
}

const kernel = await Kernel.open();
kernel.put("Look after the fern.");
for await (const want of kernel) {
  //: show
  if (want.type === "ask_model") {
    // Changes what is sent, not what is kept.
    const now: Message = { role: "user", content: today() };
    if (money <= 0)
      want.refuse(); // the turn ends here
    else want.start(() => model([...want.messages, now]));
    //: skip
    money -= 1;
    //: end
  }
  if (want.type === "may_call") {
    // Only this call waits, not the program.
    if (want.name === "bash") want.start(() => askTheUser(want));
    // It runs, but as you want it.
    else want.run({ args: { ...want.args, limit: 5 } });
  }
  //: end
  if (want.type === "call_tool") want.start(tools);
  if (want.type === "turn_over") break;
}
for (const { content } of kernel.line.slice(2)) console.log(content);

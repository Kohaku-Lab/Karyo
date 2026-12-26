import { load } from "@kohaku-lab/karyo";
import type { Message, ToolCall } from "@kohaku-lab/karyo";
import { Host } from "./host.mts";

const answers: (string | ToolCall)[][] = [
  [
    { id: "a", name: "bash", args: { line: "rm -r fern" } },
    { id: "b", name: "search", args: { words: "shade" } },
  ],
  ["The fern likes the shade."],
];
async function* model(_: Message[]) {
  yield* answers.shift()!;
}
const search = async ({ words, limit }: any) =>
  `${limit} pages about ${words}`;
const today = () => "It is Sunday.";
const core = (await load()).open();

//: show
const host = new Host(core, {
  model(messages) {
    // Changes what is sent, not what is kept.
    return model([...messages, { role: "user", content: today() }]);
  },
  may({ name, args }) {
    if (name === "bash") return { refuse: "The user does not want that." };
    // It runs, but as you want it.
    if (name === "search")
      return { run: { args: { ...(args as object), limit: 5 } } };
    return { run: {} };
  },
  tools: { search },
});
//: end
host.put("Look after the fern.");
await host.allDone();
for (const { content } of core.look().messages.slice(2)) console.log(content);

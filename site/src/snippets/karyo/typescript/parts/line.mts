import { load } from "@kohaku-lab/karyo";

const core = (await load()).open();
core.step({
  type: "switch_line",
  pieces: [
    { role: "user", content: "Read the contract." },
    { role: "assistant", content: "Three thousand lines." },
  ],
});
const before = core.look();
core.step({
  type: "switch_line",
  pieces: [[0, 1], { role: "assistant", content: "(shortened)" }],
});
const now = core.look();
console.log(
  before.line,
  before.messages.at(-1)?.content,
  "|",
  now.line,
  now.messages.at(-1)?.content,
);

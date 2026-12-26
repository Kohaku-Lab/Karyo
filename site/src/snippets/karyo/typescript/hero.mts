/** The agent of the first screen as it runs. Prints each step: which part of the picture, and what is said. */
import { load } from "@kohaku-lab/karyo";
import type { Core, Input, ToolCall } from "@kohaku-lab/karyo";
import { Host as Plain } from "./host.mts";
import type { Yours } from "./host.mts";
import { keep, kept } from "./kept.mts";

const steps: [string, number | string][] = [];
const named = ({ name, args }: { name: string; args: any }) =>
  `${name}(${args.it})`;

class Host extends Plain {
  constructor(core: Core, yours: Yours) {
    super(core, {
      ...yours,
      see(want) {
        if (want.type === "ask_model")
          steps.push(["ask", want.messages.length]);
        if (want.type === "may_call")
          steps.push(["may", named(want.tool_call)]);
        if (want.type === "call_tool")
          steps.push(
            ["rows", kept("garden").length],
            ["call", named(want.run)],
          );
        if (want.type === "turn_over") steps.push(["over", want.how]);
      },
    });
  }
  override happened(...inputs: Input[]) {
    for (const one of inputs) {
      if (one.type === "event") steps.push(["put", `${one.content}`]);
      if (one.type === "model_said") steps.push(["said", `${one.content}`]);
      if (one.type === "model_called")
        steps.push(["said", named(one.tool_call)]);
      if (one.type === "call_decided")
        steps.push(["decide", Object.keys(one.decision)[0]!]);
      if (one.type === "tool_result")
        steps.push(["result", `${one.content}`]);
    }
    super.happened(...inputs);
  }
}

const fern: ToolCall = { id: "a", name: "water", args: { it: "fern" } };
const answers = [
  ["I water it right now.", fern],
  ["The fern has its water."],
];
async function* model() {
  yield* answers.shift()!;
}
const tools = {
  water: async ({ it }: { it: string }) => `The ${it} has a litre.`,
};

//: show
const karyo = await load();
const core = karyo.open({ rows: kept("garden") });
const host = new Host(core, {
  model, //= ask said
  tools, //= call result
  //= may
  may({ name }) {
    if (name === "delete") return { refuse: "The user does not want that." };
    return { run: {} }; //= decide
  },
  keep(rows) {
    keep("garden", rows); //= rows
  },
});
host.put("Water the fern."); //= put
await host.allDone(); //= over
//: end
console.log(JSON.stringify(steps));

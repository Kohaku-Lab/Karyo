/** The smallest agent: a model, one tool, one message. The answers are written down before. */
import { load } from "../dist/index.js";
import type { Input } from "../dist/index.js";

const answers: ((request: number) => Input)[] = [
  (request) => ({ type: "model_called", request, tool_call: { id: "a", name: "look", args: { at: "fern" } } }),
  (request) => ({ type: "model_said", request, content: "It is dry." }),
];

const core = (await load()).open();
const left = core.step({ type: "event", content: "How is the fern?" });
for (let want = left.shift(); want !== undefined; want = left.shift()) {
  switch (want.type) {
    case "ask_model":
      left.push(...core.step(answers.shift()!(want.request), { type: "model_done", request: want.request }));
      break;
    case "may_call":
      left.push(...core.step({ type: "call_decided", question: want.question, decision: { run: {} } }));
      break;
    case "call_tool":
      console.log("run", want.run.name, want.run.args);
      left.push(...core.step({ type: "tool_result", call: want.call, content: "dry" }));
      break;
    case "turn_over":
      console.log("over:", want.how);
  }
}
for (const one of core.look().messages) console.log(one.role.padEnd(10), one.content ?? "(calls)");
core.free();

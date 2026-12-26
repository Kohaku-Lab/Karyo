/** The smallest whole agent: a model, one tool, one message. */
import { load } from "../dist/index.js";
import type { Input, Message } from "../dist/index.js";

/** Stands in for your model service: it asks for the tool, then answers. */
function model(messages: Message[], request: number): Input {
  return messages.at(-1)!.role === "user"
    ? { type: "model_called", request, tool_call: { id: "a", name: "look", args: { at: "fern" } } }
    : { type: "model_said", request, content: "It is dry." };
}

const look = (_args: unknown) => "dry";

const core = (await load()).open();
const wants = core.step({ type: "event", content: "How is the fern?" });
for (let want = wants.shift(); want !== undefined; want = wants.shift()) {
  switch (want.type) {
    case "ask_model": {
      const { request, messages } = want;
      wants.push(...core.step(model(messages, request), { type: "model_done", request }));
      break;
    }
    case "may_call": // may this call run? yes, as the model wrote it
      wants.push(...core.step({ type: "call_decided", question: want.question, decision: { run: {} } }));
      break;
    case "call_tool":
      wants.push(...core.step({ type: "tool_result", call: want.call, content: look(want.run.args) }));
      break;
  }
}
for (const message of core.look().messages) console.log(message.role.padEnd(10) + (message.content ?? "(tool call: look)"));
core.free();

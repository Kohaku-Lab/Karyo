/** The smallest agent without `Kernel`: `Core` is stepped, and the loop is yours. */
import { load } from "@kohaku-lab/karyo";
import type { Input, Message } from "@kohaku-lab/karyo";

/** Your model service goes here. This one calls the tool, then answers. */
function model(messages: Message[], request: number): Input {
  if (messages.at(-1)!.role !== "user") {
    return { type: "model_said", request, content: "It is dry." };
  }
  const tool_call = { id: "a", name: "look", args: { at: "fern" } };
  return { type: "model_called", request, tool_call };
}

const look = (_args: unknown) => "dry";

const core = (await load()).open();
const wants = core.step({ type: "event", content: "How is the fern?" });
let want;
while ((want = wants.shift())) {
  switch (want.type) {
    case "ask_model": {
      const { request, messages } = want;
      const said = model(messages, request);
      wants.push(...core.step(said, { type: "model_done", request }));
      break;
    }
    case "may_call": {
      // May this call run? Yes, as the model wrote it.
      const { question } = want;
      const decision = { run: {} };
      wants.push(...core.step({ type: "call_decided", question, decision }));
      break;
    }
    case "call_tool": {
      const { call, run } = want;
      const content = look(run.args);
      wants.push(...core.step({ type: "tool_result", call, content }));
      break;
    }
  }
}
for (const message of core.look().messages) {
  const text = message.content ?? "(tool call: look)";
  console.log(message.role.padEnd(10) + text);
}
core.free();

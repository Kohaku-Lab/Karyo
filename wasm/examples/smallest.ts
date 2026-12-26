/** The smallest whole agent: a model, one tool, one message. */
import { Kernel, ToolCall } from "@kohaku-lab/karyo";
import type { Message } from "@kohaku-lab/karyo";

/** Your model service goes here. This one calls the tool, then answers. */
async function* model(messages: Message[]) {
  if (messages.at(-1)!.role === "user") {
    yield new ToolCall("a", "look", { at: "fern" });
  } else {
    yield "It is dry.";
  }
}

const tools = {
  look: async (_: { at: string }) => "dry",
};

const kernel = await Kernel.open();
kernel.put("How is the fern?");
for await (const want of kernel) {
  if (want.type === "ask_model") want.start(() => model(want.messages));
  if (want.type === "may_call") want.run(); // may this call run? yes
  if (want.type === "call_tool") want.start(tools);
  if (want.type === "turn_over") break;
}
for (const message of kernel.line) {
  const text = message.content ?? "(tool call: look)";
  console.log(message.role.padEnd(10) + text);
}

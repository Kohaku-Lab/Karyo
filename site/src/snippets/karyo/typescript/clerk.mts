import { Kernel, ToolCall } from "@kohaku-lab/karyo";
import type { Message } from "@kohaku-lab/karyo";

const { OPENAI_API_KEY, OPENAI_BASE_URL = "https://api.openai.com/v1" } =
  process.env;
const STOCK: Record<string, number> = { fern: 3, moss: 12 };
const CHECK_STOCK = {
  name: "check_stock",
  description: "How many of a plant we have.",
  parameters: {
    type: "object",
    properties: { item: { type: "string" } },
    required: ["item"],
  },
};

const tools = {
  check_stock: async ({ item }: { item: string }) =>
    `${item}: ${STOCK[item] ?? 0}`,
};

const sent = ({ role, content, tool_call_id, calls }: Message) => ({
  role,
  content: content ?? null,
  tool_call_id,
  tool_calls: calls?.map(({ id, name, args }) => ({
    id,
    type: "function",
    function: { name, arguments: JSON.stringify(args) },
  })),
});

async function* model(messages: Message[], signal: AbortSignal) {
  const answer = await fetch(`${OPENAI_BASE_URL}/chat/completions`, {
    method: "POST",
    signal,
    headers: {
      "content-type": "application/json",
      authorization: `Bearer ${OPENAI_API_KEY}`,
    },
    body: JSON.stringify({
      model: "your-model",
      messages: messages.map(sent),
      tools: [{ type: "function", function: CHECK_STOCK }],
    }),
  });
  if (!answer.ok) throw answer;
  const said = (await answer.json()).choices[0].message;
  if (said.content) yield said.content;
  for (const { id, function: call } of said.tool_calls ?? []) {
    yield new ToolCall(id, call.name, JSON.parse(call.arguments));
  }
}

const clerk = await Kernel.open();
clerk.add(
  "system",
  "You keep a small plant shop. Answer in one or two sentences.",
);
clerk.put("Can I sell five ferns?");
for await (const want of clerk) {
  if (want.type === "ask_model")
    want.start((signal) => model(want.messages, signal));
  if (want.type === "may_call") want.run();
  if (want.type === "call_tool") want.start(tools);
  if (want.type === "turn_over") break;
}
console.log(clerk.lastAnswer);

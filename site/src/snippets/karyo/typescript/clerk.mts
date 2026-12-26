import { load } from "@kohaku-lab/karyo";
import type { Message, ToolCall } from "@kohaku-lab/karyo";
import { Host } from "./host.mts";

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

async function check_stock({ item }: { item: string }) {
  return `${item}: ${STOCK[item] ?? 0}`;
}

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

async function* model(
  messages: Message[],
  signal: AbortSignal,
): AsyncGenerator<string | ToolCall> {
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
  if (!answer.ok) throw new Error(`the service answers ${answer.status}`);
  const said = (await answer.json()).choices[0].message;
  if (said.content) yield said.content;
  for (const { id, function: call } of said.tool_calls ?? []) {
    yield { id, name: call.name, args: JSON.parse(call.arguments) };
  }
}

const content =
  "You keep a small plant shop. Answer in one or two sentences.";
const clerk = new Host((await load()).open(), {
  model,
  tools: { check_stock },
});
clerk.happened({
  type: "switch_line",
  pieces: [[0], { role: "system", content }],
});
clerk.put("Can I sell five ferns?");
await clerk.allDone();
console.log(clerk.core.look().messages.at(-1)?.content);

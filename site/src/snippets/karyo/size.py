import asyncio
import json

from karyo.creature import AskModel, CallTool, Kernel, MayCall, ToolCall, TurnOver
from openai import AsyncOpenAI

service = AsyncOpenAI()
STOCK = {"fern": 3, "moss": 12}
CHECK_STOCK = {
    "name": "check_stock",
    "description": "How many of a plant we have.",
    "parameters": {
        "type": "object",
        "properties": {"item": {"type": "string"}},
        "required": ["item"],
    },
}

async def check_stock(item):
    return f"{item}: {STOCK.get(item, 0)}"

def sent(message):
    out = {"role": message.role, "content": message.content}
    if message.tool_call_id:
        out["tool_call_id"] = message.tool_call_id
    if message.calls:
        out["tool_calls"] = [
            {
                "id": call.id,
                "type": "function",
                "function": {"name": call.name, "arguments": json.dumps(call.args)},
            }
            for call in message.calls
        ]
    return out

async def model(messages):
    answer = await service.chat.completions.create(
        model="your-model",
        messages=[sent(message) for message in messages],
        tools=[{"type": "function", "function": CHECK_STOCK}],
    )
    said = answer.choices[0].message
    if said.content:
        yield said.content
    for call in said.tool_calls or ():
        yield ToolCall(call.id, call.function.name, json.loads(call.function.arguments))

async def main():
    clerk = Kernel()
    clerk.add("system", "You keep a small plant shop. Answer in one or two sentences.")
    clerk.put("Can I sell five ferns?")
    async for want in clerk:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():
                want.run()
            case CallTool("check_stock", args):
                want.start(check_stock(**args))
            case TurnOver():
                break
    print(clerk.line[-1].content)

asyncio.run(main())

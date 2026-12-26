"""Three calls at once, two of them in order."""

import asyncio

from karyo.creature import AskModel, CallTool, Kernel, MayCall, ToolCall, TurnOver


async def model(messages):
    if messages[-1].role == "user":
        yield ToolCall("a", "water", {"it": "fern"})
        yield ToolCall("b", "water", {"it": "moss"})
        yield ToolCall("c", "look", {"it": "door"})
    else:
        yield "Both have water, and the door is shut."


async def water(it):
    print(f"water {it} begins")
    await asyncio.sleep(0.05)
    print(f"water {it} ends")
    return "done"


async def look(it):
    await asyncio.sleep(0.01)
    print(f"look {it}")
    return "shut"


async def main():
    tools = {"water": water, "look": look}
    kernel = Kernel()
    kernel.put("Water them, and look at the door.")
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall(name):
                want.run(ordered=name == "water")
            case CallTool(name, args):
                want.start(tools[name](**args))
            case TurnOver():
                break
    print(kernel.line[-1].content)


asyncio.run(main())

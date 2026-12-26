"""One call is refused by a rule, and one waits for the user."""

import asyncio

from karyo.creature import AskModel, CallTool, Kernel, MayCall, ToolCall, TurnOver


async def model(messages):
    if messages[-1].role == "user":
        yield "I tidy up. "
        yield ToolCall("a", "delete", {"it": "shed"})
        yield ToolCall("b", "water", {"it": "fern"})
    else:
        yield "The fern has water, and the shed stays."


async def water(it):
    return f"The {it} has a litre."


async def ask_the_user(want):
    """Until it is decided, a new message waits too. To talk on meanwhile, ask inside the tool."""
    print(f"May I {want.name} the {want.args['it']}?")
    await asyncio.sleep(0.01)  # the user thinks
    print("Yes.")
    want.run()


async def main():
    tools = {"water": water}
    kernel = Kernel()
    kernel.put("Tidy up the garden.")
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall("delete"):
                want.refuse("Nothing is deleted here.")
            case MayCall():
                want.start(ask_the_user(want))  # only this call waits, not the program
            case CallTool():
                want.start(tools)
            case TurnOver():
                break
    for one in kernel.line:
        print(f"{one.role}: {one.content}")


asyncio.run(main())

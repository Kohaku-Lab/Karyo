"""A model that streams: its words are on the screen as they come, its tool runs before it has
finished its sentence, and it answers a second message while that tool still runs."""

import asyncio

from karyo.creature import (
    AskModel,
    CallTool,
    Kernel,
    MayCall,
    Session,
    ToolCall,
    TurnOver,
)

watered, answered = asyncio.Event(), asyncio.Event()
thought = {"type": "thinking", "thinking": "First the water.", "signature": "c2lnbmVk"}
answers = iter(
    [
        [
            thought,
            "I water ",
            "it ",
            ToolCall("a", "water", {"it": "fern"}),
            "right ",
            "now.",
        ],
        ["Yes, ", "the water ", "is still ", "running."],
        ["The fern ", "has ", "its water."],
    ]
)


async def model(messages):
    """A service would send its pieces over the network like this, one by one."""
    for piece in next(answers):
        await asyncio.sleep(0.01)
        yield piece
        if isinstance(piece, ToolCall):
            await watered.wait()  # the tool begins although this sentence is not whole


async def ask(want):
    """Give each piece on at once, as ``want.answer_all`` does, and show it."""
    async for piece in model(want.messages):
        if isinstance(piece, str):
            print("   model:", piece)
        want.answer(piece)


async def water(it):
    print("   water begins")
    watered.set()
    await answered.wait()  # until the model has answered the second message
    return f"The {it} has a litre."


async def bus(kernel):
    async for want in kernel:
        match want:
            case AskModel():
                want.start(ask(want))  # the answer is whole when this returns
            case MayCall():
                want.run()
            case CallTool("water", args):
                want.start(water(**args))
            case TurnOver(how):
                print("turn over:", how)
                answered.set()


async def main():
    session = Session()
    kernel = Kernel(session)
    way = asyncio.create_task(bus(kernel))
    print("user: Water the fern.")
    kernel.put("Water the fern.")
    await watered.wait()
    print("user: Are you there?")
    kernel.put("Are you there?")
    await kernel.all_done()

    print("the first answer, in the order in which it was written")
    for block in kernel.line[1].blocks:
        print("  ", block)
    way.cancel()


asyncio.run(main())

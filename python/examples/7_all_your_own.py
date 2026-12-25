"""An agent with everything of your own: model, tool, trigger, plugin, output, session."""

import asyncio
import tempfile
from pathlib import Path

from karyo.creature import (
    AskModel,
    CallTool,
    Kernel,
    MayCall,
    Session,
    ToolCall,
    VaultStorage,
)
from models import scripted

model = scripted(  # or ``service("...")``
    [
        "I look. ",
        ToolCall("a", "water", {"litres": 1}),
        ToolCall("b", "water", {"litres": 90}),
    ],
    ["The fern had its litre.\n"],
    ["Evening: all is well.\n"],
)


async def tool(litres):
    return f"{litres} litres are poured"


async def trigger(kernel):
    """A timer. It puts an event, and its turn is its own."""
    await asyncio.sleep(0.1)
    await kernel.put("It is evening.", sender="clock", own_turn=True)


def plugin(want):
    if want.args["litres"] > 10:
        want.refuse("That would drown it.")
    else:
        want.run()


async def output(pieces):
    async for piece in pieces:
        print(
            piece if isinstance(piece, str) else f"[{piece.name} {piece.args}]\n",
            end="",
        )
        yield piece


async def bus(kernel):
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(output(model(messages))))
            case MayCall():
                plugin(want)
            case CallTool("water", args):
                want.start(tool(**args))


async def main():
    session = Session(VaultStorage(Path(tempfile.mkdtemp()) / "garden"))
    kernel = Kernel(session, "gardener")
    way = asyncio.create_task(bus(kernel))
    evening = asyncio.create_task(trigger(kernel))
    await kernel.put("Water the fern.")
    await evening
    await kernel.close()
    await way


asyncio.run(main())

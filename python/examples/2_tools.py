"""Tools: two at once, ordered ones, one in the background, a word in between, a stop."""

import asyncio

from bus import bus
from karyo.creature import Kernel, ToolCall
from models import scripted, show

far_away = asyncio.Event()
asleep = asyncio.Event()


async def tool(want):
    print(f"   {want.name} {want.args} begins")
    if want.args.get("at") == "far away":
        await far_away.wait()
    if want.name == "sleep":
        asleep.set()
        await asyncio.Event().wait()  # it never wakes by itself
    return f"{want.name} is done"


def may(want):
    # Watering goes one after the other, and growing reports later.
    want.run(ordered=want.name == "water", background=want.name == "grow")


async def main():
    model = scripted(
        [
            ToolCall("a", "look", {"at": "shelf"}),
            ToolCall("b", "look", {"at": "door"}),
            ToolCall("c", "water", {"it": "fern"}),
            ToolCall("d", "water", {"it": "moss"}),
        ],
        ["Both have water."],
        [
            "It grows, I tell you when it is done.",
            ToolCall("e", "grow", {"it": "leaf"}),
        ],
        ["There is a new leaf."],
        [ToolCall("f", "look", {"at": "far away"})],
        ["Yes, I hear you. I am still looking."],
        ["I have seen it."],
        [ToolCall("g", "sleep", {})],
        ["Awake again."],
    )
    kernel = Kernel()
    way = asyncio.create_task(bus(kernel, model, tool, may))
    await kernel.put("Look around and water them.")
    await kernel.put("Grow a leaf.")
    await kernel.all_done()

    kernel.put("Look far away.")
    await kernel.put("Are you there?")  # the running call goes to the background
    far_away.set()
    await kernel.all_done()

    turn = kernel.put("Sleep.")
    await asleep.wait()
    kernel.stop()
    print("the turn ended:", await turn)
    await kernel.put("Wake up.")
    show("the conversation", kernel.line)
    way.cancel()


asyncio.run(main())

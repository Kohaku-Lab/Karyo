"""Two agents that send each other events, and one with a helper and a plugin that writes too."""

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
from models import scripted

session = Session()  # one record for everybody
costs = session.writer("ann/costs")  # a plugin that writes
team = {}


async def helper(caller, task):
    """A sub-agent is another kernel, and for its caller a call."""
    kernel, model = Kernel(session, f"{caller}/helper"), scripted(["It is dry."])
    kernel.put(task)
    async for want in kernel:
        match want:
            case AskModel(messages):
                costs.write("cost", dollars=0.01, agent=kernel.name)
                want.start(want.answer_all(model(messages)))
            case TurnOver():
                said = kernel.line[-1].content
                await kernel.close()
                return said


async def member(name, *answers):
    kernel, model = Kernel(session, name), scripted(*answers)
    team[name] = kernel
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():
                want.run()
            case CallTool("helper", args):
                want.start(helper(name, args["task"]))
            case CallTool("send", args):
                team[args["to"]].put(args["text"], sender=name, own_turn=True)
                want.done("sent")


async def main():
    look = ToolCall("a", "helper", {"task": "Feel the earth of the fern."})
    ask_bob = ToolCall("b", "send", {"to": "bob", "text": "Will it rain?"})
    tell_ann = ToolCall("c", "send", {"to": "ann", "text": "Not today."})
    ways = [
        asyncio.create_task(member("ann", [look, ask_bob], ["I asked bob."], ["Then I water it."])),
        asyncio.create_task(member("bob", [tell_ann], ["Told her."])),
    ]
    await asyncio.sleep(0)

    await team["ann"].put("Look after the fern.")
    for name in ("bob", "ann"):
        await team[name].all_done()

    for row in session.rows():
        if row["type"] == "message":
            said = row.get("content") or [call["name"] for call in row.get("calls", ())]
            print(f"{row['row']:3} {row['writer']:11} {row['role']:9} {said}")
        elif row["type"] == "cost":
            print(f"{row['row']:3} {row['writer']:11} {row['dollars']} dollars for {row['agent']}")
    for way in ways:
        way.cancel()


asyncio.run(main())

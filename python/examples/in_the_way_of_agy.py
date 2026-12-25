"""In the way of agy, the command line of Antigravity: one setting for what is typed in mid-turn.

With ``queue`` a message waits for the end of the turn and has the next one; with
``send-immediately`` it is read after the step at hand, before the model is asked again, and
nothing that runs is stopped. One message can go the other way than the setting says. Subagents
run in the background, and the turn goes on without them. Written after the public documentation
of agy, without its code.

What differs: the documentation does not say whether queued messages go out one at a time or
together, nor how the end of a subagent is told; here it is one at a time, and an end is an event
that is read like a message that was sent immediately.
"""

import asyncio

from karyo.creature import AskModel, CallTool, Kernel, MayCall, ToolCall
from karyo.creature.core import ChooseEvents, EventsChosen
from models import scripted, show


class Agent:
    def __init__(self, model, tool, queued_messages="queue"):
        self.kernel = Kernel(choose=True, background_on_message=False)
        self.model, self.tool = model, tool
        self.queued_messages, self.queued = queued_messages, set()
        self.works = asyncio.create_task(self.run())

    def send(self, content, *, other_way=False):
        over = self.kernel.put(content)
        if (self.queued_messages == "queue") != other_way:
            self.queued.add(over)
        return over

    async def run(self):
        async for want in self.kernel:
            match want:
                case ChooseEvents(ticket, at, events):
                    chosen = [one for one in events if one.tag not in self.queued]
                    if at == "idle":
                        chosen = chosen or events[:1]
                    self.kernel.step(EventsChosen(ticket, [one.event for one in chosen]))
                case AskModel(messages):
                    want.start(want.answer_all(self.model(messages)))
                case MayCall(name):
                    want.run(background=name == "subagent")
                case CallTool(name):
                    want.start(self.tool(name))


async def main():
    builds, reads = asyncio.Event(), asyncio.Event()

    async def tool(name):
        if name == "build":
            builds.set()
            await asyncio.sleep(0.05)
        else:
            await reads.wait()
        return f"{name}: done"

    model = scripted(
        [ToolCall("a", "subagent", {}), ToolCall("b", "build", {})],
        ["It is built, and small."],
        ["Now the flowers."],
        ["The subagent is back."],
    )
    agent = Agent(model, tool)
    first = agent.send("Build a greenhouse.")
    await builds.wait()
    then = agent.send("Then plant flowers.")
    agent.send("A small one!", other_way=True)
    print("the first turn:", await first)
    print("the second turn:", await then)
    reads.set()
    await agent.kernel.all_done()
    show("the conversation", agent.kernel.line)
    await agent.kernel.close()


asyncio.run(main())

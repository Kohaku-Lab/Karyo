"""In the way of Claude Code: reading together, changing one by one, and words in mid-turn.

Calls that only read run beside each other, one that changes something runs alone. A message
that comes while calls run is read when they are over, in the same turn; a command waits for the
end of the turn, one at a time. ``send_now`` does not wait: what can go on in the background goes
there, else the turn is stopped. A stop keeps what was done and what waits. Written after the
public documentation of Claude Code, without its code.

What differs: a call begins here while the model writes on, which the documentation leaves open;
and a call in the background is named to the model by one sentence instead of a number of its own.
"""

import asyncio

from karyo.creature import AskModel, CallTool, Kernel, MayCall, ToolCall
from karyo.creature.core import ChooseEvents, EventsChosen, MoveToBackground
from models import scripted, show

READS, MOVES = {"read", "grep"}, {"bash", "agent"}


class Agent:
    def __init__(self, model, tool):
        self.kernel = Kernel(choose=True, background_on_message=False)
        self.model, self.tool = model, tool
        self.commands, self.before, self.change = set(), [], []
        self.works = asyncio.create_task(self.run())

    def say(self, content):
        return self.kernel.put(content)

    def command(self, content):
        over = self.kernel.put(content)
        self.commands.add(over)
        return over

    def send_now(self):
        calls = self.kernel.open_calls
        if calls and all(name in MOVES for _, _, name in calls):
            self.kernel.step(*[MoveToBackground(call) for call, *_ in calls])
        else:
            self.kernel.stop()

    async def run(self):
        async for want in self.kernel:
            match want:
                case ChooseEvents(ticket, at, events):
                    first = events[:1] if at == "idle" else []
                    if not (first and first[0].tag in self.commands):
                        first = [one for one in events if one.tag not in self.commands]
                    self.kernel.step(EventsChosen(ticket, [one.event for one in first]))
                case AskModel(messages):
                    self.before, self.change = [], []
                    want.start(want.answer_all(self.model(messages)))
                case MayCall(name):
                    reads = name in READS
                    want.run(after=self.change if reads else self.before)
                    self.before = [*self.before, want.id]
                    self.change = self.change if reads else [want.id]
                case CallTool(name, args):
                    want.start(self.tool(name, args))


async def main():
    tests, over = asyncio.Event(), asyncio.Event()

    async def tool(name, args):
        print("begins:", name, *args.values())
        if name == "edit":
            agent.say("Mind the roots.")
        if name == "bash":
            tests.set()
            await over.wait()
        await asyncio.sleep(0.01)
        print("ends:", name, *args.values())
        return f"{name}: done"

    def call(no, name, what):
        return ToolCall(no, name, {"what": what})

    model = scripted(
        [
            call("a", "read", "fern"),
            call("b", "grep", "moss"),
            call("c", "edit", "fern"),
            call("d", "read", "fern"),
        ],
        ["I mind them.", call("e", "bash", "tests")],
        ["They go on; here is the state."],
        ["Reviewed."],
        ["The tests are over."],
    )
    agent = Agent(model, tool)
    agent.say("Repair the fern.")
    await tests.wait()
    review = agent.command("/review")
    state = agent.say("How far are you?")
    agent.send_now()
    print("the turn:", await state)
    print("the command:", await review)
    over.set()
    await agent.kernel.all_done()
    show("the conversation", agent.kernel.line)
    await agent.kernel.close()


asyncio.run(main())

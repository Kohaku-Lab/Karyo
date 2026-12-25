"""In the way of Claude Code: reading together, changing one by one, and words in mid-turn.

Calls that only read run beside each other, one that changes something runs alone, and all begin
while the model still writes. Messages that come while calls run are read when these are over, in
the same turn; what is left when a turn ends has the next one, as one message. A command has a
turn of its own. ``send_now`` does not wait: what can go on in the background goes there, else the
turn is stopped. A stop keeps what was done and what waits, and leaves a word for the model.

Compared on 2026-12-26 with Claude Code 2.1.358 itself, given the same through its JSON input: the
order of reading and changing calls, messages while a call runs, messages while only text is
written, and a stop with a message waiting go the same way, and so does sending at once
while text is written. Commands, and sending at once while a shell command runs, exist only
at its keyboard and stand here after its documentation. No code of it is used.

What differs: the words that the model reads, and everything around the loop.
"""

import asyncio

from karyo.creature import (
    AskModel,
    CallTool,
    ChooseEvents,
    ComposeMessages,
    Kernel,
    MayCall,
    ToolCall,
    TurnOver,
)
from models import scripted, show

READS, MOVES = {"read", "grep"}, {"bash", "agent"}


class Agent:
    def __init__(self, model, tool):
        self.kernel = Kernel(choose=True, compose=True, background_on_message=False)
        self.model, self.tool = model, tool
        self.commands, self.before, self.change = set(), [], []
        self.at, self.word = None, []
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
            self.kernel.to_background()
        else:
            self.kernel.stop()

    def told(self, one):
        return f"[{one.sender}, number {one.call}, has ended] {one.content}"

    async def run(self):
        async for want in self.kernel:
            match want:
                case ChooseEvents(at, events):
                    self.at, taken = at, events[:1]
                    if at == "end":
                        taken = []
                    elif at != "idle" or taken[0].tag not in self.commands:
                        taken = [one for one in events if one.tag not in self.commands]
                    want.take(*taken)
                case ComposeMessages(events):
                    said = [one.content if one.how is None else self.told(one) for one in events]
                    aside = [f"[runs in the background as {no}]" for no in want.now_in_background]
                    if self.at == "idle" and events:
                        said, self.word = [*self.word, "\n".join(said)], []
                    want.write(*said, background_texts=aside)
                case TurnOver(how):
                    self.word = ["[stopped by the user]"] if how == "stopped" else []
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

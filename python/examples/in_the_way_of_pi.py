"""In the way of pi: a word that steers, a word that follows up, and batches of calls.

What steers is read when the calls at hand are over; what follows up waits until the agent would
stop; one message at a time each. The calls of an answer begin when it is whole, together, or
one after the other when one of the tools asks for that. A batch in which every result says
``terminate`` is the end.

Compared on 2026-12-26 with pi-agent-core 1.12.0 itself, both with the same model that says what was
written down before: the order of calls, of what steers and what follows up, and of batches that
terminate is the same step by step. No code of it is used.

What differs: after ``abort`` the model reads its half answer again, which pi keeps and leaves out
of the next request, and stopped calls have other words. A result here is a text, where pi has
blocks and details for the screen beside it; and its events for the screen are not all there.
"""

import asyncio

from karyo.creature import AskModel, CallTool, ChooseEvents, Kernel, MayCall, ToolCall
from models import scripted, show


class Agent:
    def __init__(self, model, tools, sequential=()):
        self.kernel = Kernel(choose=True, background_on_message=False)
        self.model, self.tools, self.sequential = model, tools, sequential
        self.follows, self.results, self.whole = set(), [], None
        self.works = asyncio.create_task(self.run())

    def steer(self, content):
        return self.kernel.put(content)

    def follow_up(self, content):
        over = self.kernel.put(content)
        self.follows.add(over)
        return over

    def abort(self):
        """Stop, and give back what nobody has read."""
        left = self.kernel.waiting_events
        self.kernel.drop(*left)
        self.kernel.stop()
        return left

    async def run(self):
        async for want in self.kernel:
            match want:
                case ChooseEvents(at, events):
                    steers = [one for one in events if one.tag not in self.follows]
                    follows = [one for one in events if one.tag in self.follows]
                    want.take(*steers[:1] or (follows[:1] if at != "calls" else []))
                case AskModel() if self.results and all(self.results) and not want.new_input:
                    want.skip()
                case AskModel():
                    self.results, self.whole = (
                        [],
                        asyncio.get_running_loop().create_future(),
                    )
                    want.start(self.ask(want, self.whole))
                case MayCall():
                    want.start(self.decide(want, self.whole))
                case CallTool(name, args):
                    want.start(self.call(name, args))

    async def ask(self, want, whole):
        one_by_one = False
        async for piece in self.model(want.messages):
            one_by_one |= isinstance(piece, ToolCall) and piece.name in self.sequential
            want.answer(piece)
        want.end()
        whole.set_result(one_by_one)

    async def decide(self, want, whole):
        want.run(ordered=await whole)

    async def call(self, name, args):
        content, terminate = await self.tools[name](**args)
        self.results.append(terminate)
        return content


async def main():
    digs = asyncio.Event()

    async def look(at):
        print(f"look at the {at}")
        await asyncio.sleep(0)
        print(f"seen: the {at}")
        return f"The {at} is dry.", False

    async def dig():
        print("dig")
        digs.set()
        await asyncio.sleep(0.05)
        print("dug")
        return "There is a hole.", False

    async def done():
        return "Written down.", True

    model = scripted(
        [ToolCall("a", "look", {"at": "fern"}), ToolCall("b", "look", {"at": "moss"})],
        [ToolCall("c", "look", {"at": "soil"}), ToolCall("d", "dig", {})],
        ["The moss first."],
        ["Then the fern."],
        ["In short: two dry plants."],
        [ToolCall("e", "done", {})],
    )
    agent = Agent(model, {"look": look, "dig": dig, "done": done}, sequential=["dig"])
    agent.steer("Look after the garden.")
    await digs.wait()
    last = agent.follow_up("Also sum it up.")
    agent.steer("The moss before the fern!")
    agent.steer("And be quick.")
    await last
    print("the end:", await agent.steer("Write it down."))
    show("the conversation", agent.kernel.line)
    await agent.kernel.close()


asyncio.run(main())

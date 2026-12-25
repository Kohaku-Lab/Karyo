"""The same things with a real model, each with a check of its own.

    MODEL_URL=https://.../v1  MODEL_KEY=...  python examples/with_a_real_model.py NAME

It asks at most 25 times, each time with a short conversation, and says at the end how often.
"""

import asyncio
import sys
import tempfile
from pathlib import Path

from karyo.creature import (
    AskModel,
    CallTool,
    Kernel,
    MayCall,
    Message,
    Session,
    VaultStorage,
)
from models import service, show

AT_MOST = 25
PLACE = {
    "type": "object",
    "properties": {"place": {"type": "string"}},
    "required": ["place"],
}
TOOLS = [
    {"name": "temperature", "description": "Reads a thermometer.", "parameters": PLACE},
    {
        "name": "delete",
        "description": "Deletes the notes of a place.",
        "parameters": PLACE,
    },
    {
        "name": "long_scan",
        "description": "Scans a place. It takes long.",
        "parameters": PLACE,
    },
]
READS = {"greenhouse": "31.7 degrees", "cellar": "8.3 degrees"}


class Agent:
    """A kernel, the way to the model and the tools, and what the checks look at."""

    asked = 0

    def __init__(self, model, session=None):
        self.kernel = Kernel(session, "agent")
        self.model, self.pieces, self.began = model, 0, []
        self.scan_may_end, self.scans = asyncio.Event(), asyncio.Event()
        self.way = asyncio.create_task(self.bus())

    async def bus(self):
        async for want in self.kernel:
            match want:
                case AskModel() if Agent.asked >= AT_MOST:
                    want.refuse()
                case AskModel(messages):
                    Agent.asked += 1
                    want.start(want.answer_all(self.counted(self.model(messages))))
                case MayCall("delete"):
                    want.refuse("The user does not allow this.")
                case MayCall():
                    want.run()
                case CallTool():
                    want.start(self.tool(want))

    async def counted(self, pieces):
        async for piece in pieces:
            self.pieces += 1
            yield piece

    async def tool(self, want):
        self.began.append(want.name)
        if want.name == "long_scan":
            self.scans.set()
            await self.scan_may_end.wait()
            return "The scan has found 3 snails."
        return READS.get(want.args["place"].lower(), "no thermometer there")

    @property
    def last(self):
        return self.kernel.line[-1].content or ""


async def checks(model, folder):
    agent = Agent(model)
    kernel = agent.kernel
    kernel.add(
        "system",
        "You look after a garden. Use the tools. Answer in one short sentence.",
    )

    how = await kernel.put("Say hello to the garden in about thirty words, without a tool.")
    yield "an answer, piece by piece", how == "ok" and agent.pieces > 1

    await kernel.put("How warm are the greenhouse and the cellar? Read both at once.")
    yield "two calls and their results", "31.7" in agent.last and "8.3" in agent.last

    await kernel.put("Delete the notes of the cellar. If that fails, say why.")
    refused = any(one.content == "The user does not allow this." for one in kernel.line)
    yield "a call that is refused", refused and "delete" not in agent.began

    first = kernel.put("Scan the greenhouse with long_scan.")
    scan = asyncio.create_task(agent.scans.wait())
    await asyncio.wait([scan, first], return_when=asyncio.FIRST_COMPLETED)
    await kernel.put("While that runs: how much is 6 times 7? Do not scan again.")
    said_meanwhile = "42" in agent.last or "forty-two" in agent.last.lower()
    agent.scan_may_end.set()
    await kernel.all_done()
    yield "a word while a call runs, and its end later", said_meanwhile and "3" in agent.last

    turn = kernel.put("Write three hundred words about moss, without a tool.")
    before = agent.pieces
    while agent.pieces < before + 3 and not turn.done():
        await asyncio.sleep(0.01)
    kernel.stop()
    how = await turn
    await kernel.put("Never mind the moss. Say only: ready.")
    yield "a stop in the middle", how == "stopped" and "ready" in agent.last.lower()

    summary = Message("user", "[Before: the greenhouse has 31.7 degrees. Its fern is named Otto.]")
    kernel.switch(kernel.line.grow(slice(0, 1), summary))
    await kernel.put("What is the name of the fern?")
    yield "a summary in the place of what was said", "otto" in agent.last.lower()
    await kernel.close()

    agent = Agent(model, Session(VaultStorage(folder / "garden")))
    await agent.kernel.put("Remember the word: chrysoprase. Answer only: yes.")
    agent.kernel.put("Scan the cellar with long_scan.")
    await asyncio.wait_for(agent.scans.wait(), 120)
    agent.kernel.kill()
    agent = Agent(model, Session(VaultStorage(folder / "garden")))
    await agent.kernel.all_done()
    cut_off = any("cut off" in str(one.content) for one in agent.kernel.line)
    await agent.kernel.put("Which word did I ask you to remember? Do not scan.")
    yield "killed and opened again", cut_off and "chrysoprase" in agent.last.lower()
    show("the last conversation", agent.kernel.line)
    await agent.kernel.close()


async def main():
    model, failed = service(sys.argv[1], TOOLS), 0
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        async for what, is_so in checks(model, Path(folder)):
            failed += not is_so
            print("ok    " if is_so else "NOT SO", what)
    print(f"{Agent.asked} requests")
    return failed


if __name__ == "__main__":
    sys.exit(asyncio.run(main()))

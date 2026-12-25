"""What a step costs, and what a session with many sub-agents weighs."""

import asyncio
import tempfile
import time
from pathlib import Path

from karyo.creature import (
    AskModel,
    Calls,
    CallTool,
    Kernel,
    Line,
    MayCall,
    MemoryStorage,
    Message,
    Queue,
    Session,
    ToolCall,
    VaultStorage,
    core,
)

RESULT = "a line of a file that a tool has read, about as long as this\n" * 35


class Work:
    """Drives a core without a model: ``rounds`` requests, each with two calls and some text."""

    def __init__(self, machine, session=None):
        self.machine, self.session = machine, session
        self.steps = self.said = self.commits = 0

    def step(self, *inputs):
        self.steps += 1
        left, asks, calls = list(self.machine.step(*inputs)), [], []
        while left:
            match left.pop(0):
                case core.AskModel(request=ask):
                    asks.append(ask)
                case core.CallTool(call=call):
                    calls.append(call)
                case core.CommitRows(up_to=no):
                    self.commits += 1
                    left += self.machine.step(core.RowsCommitted(self.session.commit(no)))
        return asks, calls

    def turn(self, rounds, pieces=60):
        task = "Look through the files of this folder and say what is wrong. " * 5
        self.said += len(task)
        (ask,), _ = self.step(core.Event(task))
        for number in range(rounds):
            for _ in range(pieces):
                self.step(core.ModelSaid(ask, "a word "))
            self.said += 7 * pieces
            calls = []
            for at in range(2):
                args = {"path": f"src/part_{number}/file_{at}.py"}
                self.said += len(args["path"])
                called = ToolCall(f"call_{number}_{at}", "read", args)
                calls += self.step(core.ModelCalled(ask, called, core.Run("read", args)))[1]
            self.step(core.ModelDone(ask))
            for call in calls:
                self.said += len(RESULT)
                asks = self.step(core.ToolResult(call, RESULT))[0]
            ask = asks[0]
        self.step(core.ModelSaid(ask, "It is done."))
        self.step(core.ModelDone(ask))


def clock(work):
    begin = time.perf_counter()
    work()
    return time.perf_counter() - begin


def each(name, count, work):
    """The time of one of ``count`` things that ``work`` does."""
    took = min(clock(work) for _ in range(5)) / count
    print(f"{name:52} {took * 1e6:8.2f} us")


def parts(folder):
    """Each part alone, as Python sees it."""
    queue = Queue()

    def wait_and_take():
        for number in range(1_000):
            queue.put("hello", sender=f"person {number % 10}")
        queue.claim()

    each("queue: an event put and taken, 1,000 at once", 1_000, wait_and_take)

    calls = Calls()

    def run_all():
        for answer in range(1_000):
            numbers = [calls.add(answer, ordered=True) for _ in range(3)]
            for number in numbers:
                calls.start_ready(answer)
                calls.end(number)
            calls.take_ended()

    each("calls: an ordered call from its place to its answer", 3_000, run_all)

    def talk():
        line = Line()
        for number in range(1_000):
            id = str(number)
            line.add("assistant", "I look.", calls=[ToolCall(id, "look", {"at": number})])
            line.add("tool", "It is green.", tool_call_id=id)
        return line

    each("conversation: a message added", 2_000, talk)
    line, summary = talk(), Message("user", "in short")
    for _ in range(4):
        line = line.grow(slice(None), slice(None))
    many_messages = f"conversation: a line of {len(line):,} messages grown"
    each(
        many_messages,
        10,
        lambda: [line.grow(summary, slice(2, None)) for _ in range(10)],
    )

    fact = {"text": RESULT}
    for storage in (MemoryStorage(), VaultStorage(Path(folder) / "one")):
        name, session = type(storage).__name__, Session(storage)
        writer = session.writer("a")

        def one_by_one(session=session, writer=writer):
            for _ in range(500):
                session.commit(writer.write("note", said=fact))

        def together(session=session, writer=writer):
            for _ in range(500):
                writer.write("note", said=fact)
            session.commit()

        each(f"session and {name}: a row of 2.2 KB, each committed", 500, one_by_one)
        each(f"session and {name}: 500 such rows in one commit", 500, together)
        rows = len(session.rows())
        each(f"session and {name}: a row read, of {rows:,}", rows, session.rows)


def main():
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        parts(folder)

    work = Work(core.Core())
    took = clock(lambda: [work.turn(10) for _ in range(20)])
    print(f"{'core: a step, with conversation and calls':52} {took / work.steps * 1e6:8.2f} us")

    machine = core.Core()
    machine.step(core.Event("x"))
    piece = core.ModelSaid(1, "a word ")
    each(
        "core: a piece of text",
        20_000,
        lambda: [machine.step(piece) for _ in range(20_000)],
    )
    asyncio.run(whole())

    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        many(folder)


async def whole():
    """A turn as a program sees it, with a model and a tool that answer at once."""

    async def model(messages):
        if messages[-1].role == "user":
            yield ToolCall("a", "look", {})
        else:
            for _ in range(20):
                yield "a word "

    async def tool():
        return "It is green."

    async def bus():
        async for want in kernel:
            match want:
                case AskModel(messages):
                    want.start(want.answer_all(model(messages)))
                case MayCall():
                    want.run()
                case CallTool():
                    want.start(tool())

    for session in (None, Session()):
        kernel = Kernel(session)
        way = asyncio.create_task(bus())
        begin = time.perf_counter()
        for _ in range(200):
            await kernel.put("Look.")
        took = (time.perf_counter() - begin) / 200
        what = "with a session in memory" if session else "without a session"
        print(f"{'Kernel: a turn with one call, ' + what:52} {took * 1e6:8.0f} us")
        way.cancel()


def many(folder):
    """One session with an agent and 50 sub-agents."""
    path = Path(folder) / "session"
    session = Session(VaultStorage(path))
    names = ["main", *(f"main/helper_{number}" for number in range(50))]
    agents = [Work(core.Core.open(session, name), session) for name in names]
    took = clock(lambda: [agent.turn(10) for agent in agents])
    said, commits = sum(a.said for a in agents), sum(a.commits for a in agents)
    rows = session.rows()
    kinds = {}
    for row in rows:
        kinds[row["type"]] = kinds.get(row["type"], 0) + 1
    print(f"50 sub-agents, 10 rounds each: {len(rows)} rows {kinds}")
    size, journal = (Path(f"{path}{end}").stat().st_size / 1e6 for end in ("", "-wal"))
    print(f"   {said / 1e6:.2f} MB said, {size:.2f} MB in the file, {journal:.2f} MB beside it")
    print(f"   {commits} commits, {took / commits * 1e3:.2f} ms each with all around it")
    took = clock(lambda: session.resume_point("main/helper_7"))
    print(f"   where one of them stands: {took * 1e3:.1f} ms")


if __name__ == "__main__":
    main()

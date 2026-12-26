"""Kernels of all languages do the same with the same dice. See courses/kernels.md."""

import asyncio
import os
import unittest
import zlib
from contextlib import suppress
from pathlib import Path

from karyo.creature import (
    AskModel,
    CallTool,
    ChooseEvents,
    ComposeMessages,
    Kernel,
    MayCall,
    Session,
    ToolCall,
    TurnOver,
    WaitForModel,
    WrapUpTurn,
    core,
)

RECORD = Path(__file__).parents[2] / "courses" / "kernels.txt"
SEEDS, STEPS = 400, 60
NAMES = ("look", "dig", "ask")


class Dice:
    def __init__(self, seed):
        self.state = seed

    def roll(self, sides):
        self.state = (self.state * 1103515245 + 12345) & 0x7FFFFFFF
        return (self.state >> 8) % sides


class Disk:
    """It refuses some of the writes, by their number."""

    def __init__(self, seed):
        self.seed, self.writes, self.kept, self.states = seed, 0, {}, {}

    def write(self, rows, states):
        self.writes += 1
        if (self.writes * 7 + self.seed) % 5 == 0:
            raise OSError("no room")
        self.kept |= {no: (name, row) for no, name, row in rows}
        self.states |= {(name, key): state for name, key, state in states}

    def rows(self, after):
        return [(no, *self.kept[no]) for no in sorted(self.kept) if no > after]

    def state(self, name, key):
        return self.states.get((name, key))


class Course:
    def __init__(self, seed):
        self.dice, self.trace, self.hands, self.count = Dice(seed), [], [], 0
        self.disk = Disk(seed) if seed % 2 else None
        self.asks = {"choose": seed % 5 == 1, "compose": seed % 7 == 2}
        self.asks |= {"wait": seed % 3 == 1, "wrap_up": seed % 4 == 3}
        self.names, self.last, self.refused, self.kernel = {}, None, False, None

    def say(self, *words):
        self.trace.append(" ".join(str(word) for word in words))

    def next(self, letter):
        self.count += 1
        return f"{letter}{self.count}"

    def open(self):
        session = self.disk and Session(self.disk)
        self.names, self.last, self.hands, self.refused = {}, None, [], False
        self.fresh = []
        self.kernel = Kernel(
            session, on_notice=self.notice, rerun=lambda run: run.name == "ask", **self.asks
        )
        self.reader = asyncio.create_task(self.read(self.kernel, self.fresh))

    async def read(self, kernel, fresh):
        async for want in kernel:
            fresh.append(want)

    def look(self):
        """Take in hand what has come."""
        for want in self.fresh:
            self.hands.append(want)
            match want:
                case AskModel(messages):
                    last = shown(messages[-1])
                    self.say("ask", len(messages), want.new_input, want.half_answer, last)
                case MayCall(name):
                    self.say("may", name, want.id)
                case CallTool(name):
                    self.say("call", want.call, name, want.id)
                case ChooseEvents(at, events):
                    self.say("choose", at, *(one.content for one in events))
                case ComposeMessages(events):
                    said = (f"{one.sender}:{one.content}" for one in events)
                    self.say("compose", len(want.now_in_background), want.busy, *said)
                case WaitForModel():
                    self.say("wait")
                case WrapUpTurn(how):
                    self.say("wrap", how, *want.background)
                case TurnOver(how):
                    self.say("over", how)
                    self.hands.remove(want)
        self.fresh.clear()

    def notice(self, one):
        match one:
            case core.TurnBegan():
                self.say("- began")
            case core.CallWaits(call, behind):
                self.say("- waits", call, behind)
            case core.CallInBackground(call, still_blocks):
                self.say("- background", call, still_blocks)
            case core.EventSettled(tag, how) if tag in self.names:
                self.say("- settled", self.names[tag], how)
            case core.LineSwitched():
                self.say("- switched")
            case core.RowsNotCommitted(up_to):
                self.say("- refused", up_to)
                self.refused = True

    async def settle(self):
        still = 0
        while still < 2:
            still = 0 if self.kernel._host.commits else still + 1
            await asyncio.sleep(0 if still else 0.0002)
            for _ in range(4):
                await asyncio.sleep(0)
        self.look()
        gone = [one for one in self.hands if one.cancelled.is_set()]
        for one in gone:
            if not isinstance(one, CallTool):
                self.hands.remove(one)
                self.say("gone")

    def answer(self, want):
        roll = self.dice.roll
        match want:
            case AskModel():
                match roll(6):
                    case 0 | 1:
                        want.answer(self.next("t"))
                        return
                    case 2 | 3:
                        name = NAMES[roll(3)]
                        want.answer(ToolCall(self.next("c"), name, "x"))
                        return
                    case 4:
                        want.end()
                    case 5:
                        want.fail("away", temporary=roll(2) == 0)
            case MayCall():
                match roll(4):
                    case 0:
                        want.refuse("no")
                    case 1:
                        want.run()
                    case 2:
                        want.run(ordered=True)
                    case 3:
                        want.run(background=True)
            case CallTool():
                if want.cancelled.is_set():
                    want.stopped()
                elif roll(3) == 0:
                    want.fail(self.next("f"))
                else:
                    want.done(self.next("r"))
            case ChooseEvents():
                want.take(*[one for one in want.events if roll(2)])
            case ComposeMessages(events):
                texts = [self.next("b") for _ in want.now_in_background]
                want.write(*[f"m:{one.content}" for one in events], background_texts=texts)
            case WaitForModel():
                want.over("time" if roll(3) else "gave_up")
            case WrapUpTurn():
                want.done()
        self.hands.remove(want)

    def put(self, how):
        name = self.next("u")
        more = [{}, {}, {"own_turn": True}, {"wakes": False}][how]
        self.last = self.kernel.put(name, "ann" if self.dice.roll(3) == 0 else "user", **more)
        self.names[self.last] = name

    def switch(self, says):
        line = self.kernel.line
        end = self.dice.roll(len(line) + 1)
        try:
            if says:
                name = self.next("e")
                self.last = self.kernel.switch(line.grow(slice(0, end)), name)
                self.names[self.last] = name
            else:
                self.kernel.switch(line.grow(slice(0, end)))
        except (core.Misuse, ValueError):
            self.say("no line")

    async def step(self):
        roll = self.dice.roll
        if self.refused:
            self.refused = False
            return self.kernel.skip_commit() if roll(2) else self.kernel.commit_again()
        what = roll(20)
        if what < 12 and self.hands:
            return self.answer(self.hands[roll(len(self.hands))])
        calls = self.kernel.open_calls
        match what:
            case 13:
                self.kernel.stop()
            case 14 if calls:
                self.kernel.stop(calls[roll(len(calls))][0])
            case 15 if calls:
                self.kernel.to_background(calls[roll(len(calls))][0])
            case 16 if self.last is not None:
                self.kernel.drop(self.last, stop=roll(2) == 1)
            case 17:
                self.switch(roll(2) == 1)
            case 18 if self.disk:
                self.kernel.kill()
                await self.reader
                self.say("again")
                self.open()
            case _:
                self.put(roll(4))

    async def run(self):
        self.open()
        for at in range(STEPS):
            await self.settle()
            self.say(f"{at}.")
            await self.step()
        await self.settle()
        self.say("the end")
        for one in self.kernel.line:
            self.say(shown(one))
        self.say(*(f"{call}:{name}" for call, _, name in self.kernel.open_calls))
        self.kernel.kill()
        await self.reader
        rows = self.disk.rows(0) if self.disk else []
        return self.trace, zlib.crc32(b"".join(row for *_, row in rows))


def shown(one):
    said = "|".join(part for part in one.blocks if not isinstance(part, ToolCall))
    calls = ",".join(call.id for call in one.calls)
    return f"{one.role}[{said}][{calls}][{one.tool_call_id or ''}]"


class SameDice(unittest.IsolatedAsyncioTestCase):
    async def test_the_kernels_of_all_languages_do_the_same(self):
        found = []
        with self.assertLogs("karyo.creature.aio"):
            for seed in range(SEEDS):
                trace, rows = await Course(seed).run()
                text = "\n".join(trace)
                if os.environ.get("KARYO_TRACE") == str(seed):
                    print(text)
                found.append(f"{seed} {len(trace)} {zlib.crc32(text.encode())} {rows}")
        if os.environ.get("KARYO_RECORD"):
            RECORD.write_text("\n".join(found) + "\n", "utf-8", newline="\n")
        self.assertEqual(found, RECORD.read_text("utf-8").splitlines())


if __name__ == "__main__":
    with suppress(KeyboardInterrupt):
        unittest.main()

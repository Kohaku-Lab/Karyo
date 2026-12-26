"""What only the way over to Python can break: contents, names of events, storages, threads."""

import ast
import asyncio
import subprocess
import sys
import tempfile
import threading
import unittest
from contextlib import suppress
from pathlib import Path

from karyo import _native
from karyo.creature import (
    AskModel,
    CallTool,
    Kernel,
    MayCall,
    MemoryStorage,
    Message,
    RequestFailed,
    Retry,
    Session,
    Temporary,
    ToolCall,
    TurnOver,
    VaultStorage,
    WorkFailed,
    core,
)
from karyo.creature.core import AnswerTakenBack


class Own:
    """A storage in Python."""

    def __init__(self):
        self.kept, self.states = [], {}

    def write(self, rows, states):
        self.kept += rows
        self.states.update({(name, key): value for name, key, value in states})

    def rows(self, after):
        return [row for row in self.kept if row[0] > after]

    def state(self, name, key):
        return self.states.get((name, key))


class Moody(Own):
    """Its disk refuses the first write, the second, and so on, as ``refused`` says."""

    def __init__(self, refused):
        super().__init__()
        self.refused, self.tries = refused, 0

    def write(self, rows, states):
        self.tries += 1
        if self.tries in self.refused:
            raise OSError("the disk is full")
        super().write(rows, states)


def only(wants, kind):
    return [want for want in wants if isinstance(want, kind)]


class Stub(unittest.TestCase):
    def test_the_stub_has_what_the_module_has(self):
        stub = ast.parse((Path(_native.__file__).parent / "_native.pyi").read_text("utf-8"))
        written = {one.name: one for one in stub.body if isinstance(one, ast.ClassDef)}
        self.assertEqual(set(written) - {"Storage"}, set(_native.__all__))
        for name in _native.__all__:
            of_a_fault = {"at", "wants"} if name == "Misuse" else set()
            says = set()
            for one in written[name].body:
                if isinstance(one, ast.FunctionDef):
                    says.add(one.name)
                elif isinstance(one, ast.AnnAssign):
                    says.add(one.target.id)
            is_there = {one for one in vars(getattr(_native, name)) if one[0] != "_"}
            says = {one for one in says if one[0] != "_"} - of_a_fault
            self.assertEqual(says, is_there, name)


class Contents(unittest.TestCase):
    def test_every_storage_gives_back_what_went_in(self):
        content = {
            "text": "琥珀 \U0001f9ea",
            "numbers": [0, -1, 127, 128, -(2**63), 2**64 - 1, 0.1, True, None],
            "picture": b"\x00\xff" * 40_000,
            "deep": {"a": [{"b": []}]},
        }
        with tempfile.TemporaryDirectory() as folder:
            for storage in (MemoryStorage(), Own(), VaultStorage(Path(folder) / "one")):
                with self.subTest(type(storage).__name__):
                    session = Session(storage)
                    writer = session.writer("a")
                    writer.write("note", said=content)
                    writer.set("mood", content)
                    session.commit()
                    again = Session(storage)
                    self.assertEqual(again.rows()[0]["said"], content)
                    self.assertEqual(again.get("a", "mood"), content)
                    self.assertIsNone(again.get("a", "other"))
            del storage, session, writer, again

    def test_a_session_says_which_readers_can_read_it(self):
        own = Own()
        Session(own).writer("a").write("note")
        self.assertEqual(own.states, {}, "whoever only looks writes nothing")
        session = Session(own)
        session.writer("a").write("note")
        session.commit()
        (key, format), *more = own.states.items()
        self.assertEqual(
            (key, format, more),
            (("", "format"), b"\x82\xa7version\x01\xa5needs\x01", []),
        )
        # A later one that this reader may read, and one that it may not.
        own.states[key] = b"\x83\xa7version\x09\xa5needs\x01\xa3new\xa1x"
        again = Session(own)
        again.writer("a").write("note")
        again.commit()
        self.assertIn(b"version\x09", own.states[key])
        own.states[key] = b"\x82\xa7version\x09\xa5needs\x08"
        with self.assertRaisesRegex(OSError, "format 8, this is 1"):
            Session(own)

    def test_what_a_later_version_wrote_is_read_as_well_as_can_be(self):
        own = Own()
        machine = core.Core.open(Session(own), "a")
        machine.step(core.Event("Look.", kind="drive"))
        machine.step(core.ModelSaid(1, "Green."), core.ModelDone(1))
        machine.writer.commit()
        own.kept = [(no, name, row.replace(b"drive", b"dream")) for no, name, row in own.kept]
        own.kept.append((90, "a", b"\x82\xa4type\xa5dance\xa4step\x01"))
        read = Session(own).resume_point("a").line
        self.assertEqual([one.content for one in read], [one.content for one in machine.line])

    def test_the_words_in_a_file(self):
        """They stay for years, so they are written out here."""
        machine = core.Core.open(session := Session(), "a")
        machine.step(core.Event("Look.", tag=1), core.Event("tea?", "ann", tag=2, own_turn=True))
        machine.step(core.Event("it rains", "sky", wakes=False), core.DropEvent(2))
        look = ToolCall("x", "look", {}, "sig")
        machine.step(
            core.ModelSaid(1, "I look."),
            core.ModelCalled(1, look, core.Run("see", {}, ordered=True)),
        )
        machine.step(core.RowsCommitted(session.commit()))
        machine.step(
            core.ModelSaid(1, "And."),
            core.ModelDone(1),
            core.StopTurn(for_waiting=True),
        )
        machine.step(core.ToolResult(1, "no", "ignored_stop"))
        machine.step(core.SwitchLine(machine.line.grow(slice(0, 1))))
        run = {
            "name": "see",
            "args": {},
            "ordered": True,
            "background": False,
            "notify": True,
        }
        call = {"id": "x", "name": "look", "args": {}, "extra": "sig"}
        found = {}
        for row in session.rows():
            self.assertEqual(row.pop("writer"), "a")
            del row["row"]
            found.setdefault(row.pop("type"), []).append(row)
        event = {
            "content": "Look.",
            "sender": "user",
            "kind": "person",
            "when": "shared",
        }
        self.assertEqual(found["event"][0], event)
        self.assertEqual([one["when"] for one in found["event"]], ["shared", "own_turn", "no_wake"])
        self.assertEqual(found["events_dropped"], [{"events": [2]}])
        self.assertEqual((found["turn_began"][0], found["turn_over"][0]), ({}, {"how": "stopped"}))
        self.assertEqual(
            found["call"], [{"text_before": [[0, "I look."]], "tool_call": call, "run": run}]
        )
        ended = {"call": 8, "how": "ignored_stop", "content": "no"}
        self.assertEqual(found["call_ended"], [ended])
        self.assertEqual(set(found["requests_cut"][0]), {"events"})
        self.assertEqual(found["line"][0], {"from": 0, "pieces": []})
        self.assertEqual(found["line"][1]["pieces"], [[0, 1]])
        said, answer, result = found["message"][:3]
        self.assertEqual(set(said), {"line", "role", "content", "content_row", "source_rows"})
        self.assertEqual(set(answer), {"line", "role", "content", "blocks", "calls", "call_rows"})
        self.assertEqual(
            set(result),
            {"line", "role", "content", "content_row", "tool_call_id", "source_rows"},
        )
        self.assertEqual(result["tool_call_id"], "x")

    def test_what_cannot_be_kept_changes_nothing(self):
        machine = core.Core()
        endless = []
        endless.append(endless)
        for content in (object(), {"a": {1, 2}}, 2**64, endless):
            with self.assertRaises((ValueError, OverflowError)):
                machine.step(core.Event(content))
        self.assertFalse(machine.in_turn)
        machine.step(core.Event("half a \ud83e character"))
        self.assertRegex(machine.line[0].content, "^half a \ufffd+ character$")


class Steps(unittest.TestCase):
    def test_an_event_keeps_its_name(self):
        machine, tag = core.Core(), object()
        wants = machine.step(core.Event("hello", tag=tag))
        with self.assertRaises(core.Misuse):
            machine.step(core.Event("again", tag=tag))
        ask = only(wants, core.AskModel)[0]
        wants = machine.step(core.ModelSaid(ask.request, "hi"), core.ModelDone(ask.request))
        self.assertIs(only(wants, core.EventSettled)[0].tag, tag)
        machine.step(core.Event("again", tag=tag))

    def test_a_fault_brings_the_wants_before_it(self):
        with self.assertRaises(core.Misuse) as caught:
            core.Core().step(core.Event("hello"), core.ToolResult(7, "x"))
        self.assertEqual(len(only(caught.exception.wants, core.AskModel)), 1)
        self.assertEqual(caught.exception.at, 1)

    def test_a_line_that_was_given_out_stays_as_it_was(self):
        machine = core.Core()
        machine.add("system", "be kind")
        ask = only(machine.step(core.Event("hello")), core.AskModel)[0]
        machine.step(core.ModelSaid(ask.request, "hi"), core.ModelDone(ask.request))
        self.assertEqual([one.role for one in ask.line], ["system", "user"])
        self.assertEqual([one.role for one in machine.line[1:]], ["user", "assistant"])

    def test_a_question_waits_for_its_answer_after_a_restart(self):
        storage = MemoryStorage()
        machine = core.Core.open(Session(storage), "a")
        ask = only(machine.step(core.Event("choose")), core.AskModel)[0].request
        said = ToolCall("x", "ask", {"what": "red or blue?"})
        machine.step(core.ModelCalled(ask, said, core.Run("ask", said.args)))
        look = core.Run("look", {}, after=["x"])
        machine.step(core.ModelCalled(ask, ToolCall("y", "look", {}), look), core.ModelDone(ask))
        machine.writer.commit()

        session = Session(storage)
        point = session.resume_point("a")
        self.assertEqual([one.run.after for one in point.open_calls], [[], ["x"]])
        for one in point.open_calls:
            one.rerun = one.run.name == "ask"
        machine = core.Core(point, session.writer("a"))
        call = only(machine.start(), core.CallTool)[0]
        self.assertEqual((call.id, call.run.args), ("x", {"what": "red or blue?"}))
        wants = machine.step(core.ToolResult(call.call, "blue"))
        self.assertEqual(len(only(wants, core.AskModel)), 1)
        answers = {one.tool_call_id: one.content for one in machine.line[-2:]}
        lost = "[cut off: it may have done some of its work]"
        self.assertEqual(answers, {"x": "blue", "y": lost})

    def test_a_call_begins_when_it_is_on_disk(self):
        machine = core.Core.open(Session(), "a")
        ask = only(machine.step(core.Event("go")), core.AskModel)[0].request
        wants = machine.step(core.ModelCalled(ask, ToolCall("x", "tool", {}), core.Run("tool", {})))
        self.assertEqual(only(wants, core.CallTool), [])
        while commits := only(wants, core.CommitRows) or [core.CommitRows(2)]:
            wants = machine.step(core.RowsCommitted(machine.writer.commit(commits[0].up_to)))
            if only(wants, core.CallTool):
                break

    def test_a_result_is_kept_once_and_read_everywhere(self):
        session = Session(own := Own())
        machine = core.Core.open(session, "agent")
        machine.step(core.Event("Look."))
        machine.step(
            core.ModelCalled(1, ToolCall("a", "look", {}), core.Run("look", {})),
            core.ModelDone(1),
        )
        machine.step(core.RowsCommitted(session.commit()))
        machine.step(core.ToolResult(1, "thirty green leaves"))
        session.commit()
        kept = b"".join(row for _, _, row in own.rows(0))
        self.assertEqual(kept.count(b"thirty green leaves"), 1)
        end, answer = [row for row in session.rows() if row.get("content") == "thirty green leaves"]
        self.assertEqual(
            (end["type"], answer["type"], answer["content_row"]),
            ("call_ended", "message", end["row"]),
        )
        # Who asks only for what is new gets the words too.
        self.assertEqual(session.rows("agent", end["row"])[0]["content"], "thirty green leaves")

    def test_what_a_stop_cut_off_is_named_after_a_restart(self):
        session = Session()
        machine = core.Core.open(session, "agent", compose=True)

        def take(wants):
            write = next(want for want in wants if isinstance(want, core.ComposeMessages))
            machine.step(
                core.MessagesComposed(write.ticket, [one.content for one in write.events], [])
            )
            return write.cut_requests

        take(machine.step(core.Event("Water the fern.", tag="fern")))
        machine.step(core.StopTurn(for_waiting=True))
        machine.writer.close()
        self.assertEqual(session.resume_point("agent").cut_requests, ["Water the fern."])
        machine = core.Core.open(session, "agent", compose=True)
        self.assertEqual(
            take(machine.step(core.Event("Wait, first the moss."))), ["Water the fern."]
        )
        machine.step(core.ModelDone(1))
        self.assertEqual(session.resume_point("agent").cut_requests, [])
        self.assertEqual(take(machine.step(core.Event("Thanks."))), [])

    def test_an_answer_keeps_the_order_and_what_its_service_wants_back(self):
        thought = {"type": "thinking", "thinking": "Hm.", "signature": "c2ln"}
        call = ToolCall("a", "look", {}, {"thought_signature": "Zm9v"})
        own = Own()
        machine = core.Core.open(Session(own), "agent")
        machine.step(core.Event("Look."))
        machine.step(
            core.ModelSaid(1, thought),
            core.ModelSaid(1, "I "),
            core.ModelSaid(1, "look."),
            core.ModelCalled(1, call, core.Run("x", {})),
        )
        machine.writer.commit()
        half = core.Core.open(
            Session(own), "agent"
        )  # the program ended before the answer was whole
        half.step()
        self.assertEqual(half.line[1].blocks[:2], [thought, "I look."])
        self.assertEqual(half.line[1].calls[0].extra, {"thought_signature": "Zm9v"})
        machine.step(core.ModelSaid(1, "And "), core.ModelSaid(1, "wait."), core.ModelDone(1))
        machine.writer.commit()
        for line in (machine.line, Session(own).resume_point("agent").line):
            first, text, look, last = line[1].blocks
            self.assertEqual((first, text, last), (thought, "I look.", "And wait."))
            self.assertEqual((look.id, look.extra), ("a", {"thought_signature": "Zm9v"}))
            self.assertEqual(line[1].content, [thought, "I look.", "And wait."])
        again = Message("assistant", blocks=[thought, "I look.", call, "And wait."])
        self.assertEqual([again.content, len(again.calls)], [line[1].content, 1])
        row = [row for row in Session(own).rows() if row["type"] == "message"][-1]
        self.assertEqual(row["content"], line[1].content)


class Threads(unittest.TestCase):
    def test_nobody_waits_for_a_slow_disk(self):
        class Slow(Own):
            def write(self, rows, states):
                begun.set()
                gone_on.wait(10)
                super().write(rows, states)

        begun, gone_on = threading.Event(), threading.Event()
        session = Session(Slow())
        writer = session.writer("a")
        no = writer.write("note", said=1)
        thread = threading.Thread(target=session.commit, args=(no,))
        thread.start()
        self.assertTrue(begun.wait(10))
        self.assertEqual(writer.write("note", said=2), 2)
        self.assertEqual([row["said"] for row in session.rows()], [1, 2])
        gone_on.set()
        thread.join()
        self.assertEqual(session.commit(), 2)


WRITES = """
import sys
from karyo.creature import Session, VaultStorage
session = Session(VaultStorage(sys.argv[1]))
writer = session.writer("a")
while True:
    writer.write("note", text="x" * 500)
    print(session.commit(), flush=True)
"""


class Killed(unittest.TestCase):
    def test_what_was_on_disk_is_there_when_the_program_is_killed(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "one"
            command = [sys.executable, "-c", WRITES, str(path)]
            with subprocess.Popen(command, stdout=subprocess.PIPE, text=True) as program:
                seen = [int(program.stdout.readline()) for _ in range(50)]
                program.kill()
                seen += [int(line) for line in program.stdout if line.endswith("\n")]
            numbers = [row["row"] for row in Session(VaultStorage(path)).rows()]
            self.assertEqual(numbers, list(range(1, len(numbers) + 1)))
            self.assertGreaterEqual(len(numbers), seen[-1])


async def bus(kernel, model, tool=None, may=lambda want: want.run(), patience=5.0):
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():
                may(want)
            case CallTool():
                want.start(tool(want), patience)


def scripted(*answers):
    left = iter(answers)

    async def model(messages):
        for piece in next(left):
            yield piece

    return model


class Stubborn:
    """A tool that does not listen when it is told to stop."""

    def __init__(self):
        self.began, self.end, self.order = asyncio.Event(), asyncio.Event(), []

    async def __call__(self, want):
        self.order.append(want.args)
        if want.args == "first":
            self.began.set()
            while not self.end.is_set():
                with suppress(asyncio.CancelledError):
                    await self.end.wait()
        return "done"


class Kernels(unittest.IsolatedAsyncioTestCase):
    def begin(self, kernel, *args, **more):
        way = asyncio.create_task(bus(kernel, *args, **more))
        self.addAsyncCleanup(asyncio.wait, [way])
        self.addCleanup(way.cancel)

    async def test_a_call_that_does_not_stop_holds_up_nobody_for_long(self):
        tool, kernel = Stubborn(), Kernel()
        answers = scripted([ToolCall("a", "work", "first")], ["Done."])
        self.begin(kernel, answers, tool, patience=0.01)
        turn = kernel.put("work")
        await tool.began.wait()
        kernel.stop()
        self.assertEqual(await turn, "stopped")
        self.assertEqual(await kernel.put("and now?"), "ok")
        self.assertIn("still running", kernel.line[2].content)
        tool.end.set()
        await kernel.all_done()

    async def test_a_stop_before_anybody_took_the_call(self):
        kernel, closed = Kernel(), []

        async def model(messages):
            try:
                yield ToolCall("a", "work", {})
                await asyncio.Event().wait()
            finally:
                closed.append(True)

        turn = kernel.put("work")
        ask = await anext(kernel)
        ask.start(ask.answer_all(model(ask.messages)))
        (await anext(kernel)).run()
        kernel.stop()
        self.assertEqual(await turn, "stopped")
        await asyncio.wait_for(kernel.all_done(), 5)
        self.assertEqual([one.content for one in kernel.line], ["work", None, "[stopped]"])
        self.assertEqual(closed, [True])
        self.assertIsInstance(await anext(kernel), TurnOver)

    async def test_an_edit_waits_for_a_stubborn_call_only_at_the_next_ordered_one(self):
        tool, kernel = Stubborn(), Kernel()
        answers = scripted(
            [ToolCall("a", "write", "first")],
            [ToolCall("b", "write", "second"), ToolCall("c", "look", "beside")],
            ["Done."],
        )
        self.begin(kernel, answers, tool, lambda w: w.run(ordered=w.name == "write"), 0.05)
        kernel.put("one")
        await tool.began.wait()
        self.assertEqual(await kernel.switch(kernel.line.grow(), "two"), "ok")
        self.assertEqual(tool.order, ["first", "beside", "second"])
        self.assertEqual([one.role for one in kernel.line][:2], ["user", "assistant"])
        self.assertEqual(kernel.line[0].content, "two")
        tool.end.set()
        await kernel.all_done()

    async def test_calls_keep_the_order_of_the_model_however_late_they_are_allowed(
        self,
    ):
        kernel, asked = Kernel(), []

        async def tool(want):
            return want.id

        model = scripted([ToolCall("a", "slow", 1), ToolCall("b", "quick", 2)], ["Done."])
        self.begin(
            kernel,
            model,
            tool,
            lambda w: asked.append(w) if w.name == "slow" else w.run(),
        )
        turn = kernel.put("go")
        while not asked:
            await asyncio.sleep(0)
        await asyncio.sleep(0)
        asked[0].run()
        self.assertEqual(await turn, "ok")
        self.assertEqual([one.tool_call_id for one in kernel.line[2:4]], ["a", "b"])

    async def test_what_comes_while_a_summary_is_written_is_kept(self):
        kernel = Kernel()
        self.begin(kernel, scripted(["One."], ["Two."], ["Three."]))
        await kernel.put("first")
        shorter = kernel.line.grow(Message("user", "in short"), slice(2, None))
        await kernel.put("second")
        kernel.switch(shorter)
        self.assertEqual([one.content for one in kernel.line], ["in short", "second", "Two."])
        kernel.switch(shorter)  # too late: that line is left
        self.assertEqual(len(kernel.line), 3)
        kernel.switch(kernel.line.grow(slice(0, 2)), ask_again=True)
        await kernel.all_done()
        self.assertEqual([one.content for one in kernel.line][1:], ["second", "Three."])

    async def test_a_line_goes_on_under_another_name(self):
        session = Session()
        first = Kernel(session, "a")
        self.begin(first, scripted(["One."], ["Three."]))
        await first.put("first")
        bud = Kernel(session, "a/bud")
        self.begin(bud, scripted(["Two."]))
        bud.switch(first.line.grow(slice(0, 2)), any_origin=True)
        await bud.put("second")
        await first.put("third")
        await first.close()
        await bud.close()
        said = [[m.content for m in session.resume_point(name).line] for name in session.names()]
        self.assertEqual(
            said,
            [["first", "One.", "third", "Three."], ["first", "One.", "second", "Two."]],
        )
        await Kernel(session, "a").close()  # the name is free

    async def test_a_prompt_alone_asks_nobody(self):
        kernel = Kernel()
        kernel.add("system", "be kind")
        self.begin(kernel, scripted(["Hello."]))
        await kernel.all_done()
        self.assertEqual(len(kernel.line), 1)
        await kernel.put("hello")
        self.assertEqual(kernel.line[-1].content, "Hello.")

    async def test_no_call_begins_before_the_disk_has_its_row(self):
        for refused in ({1}, {2}, {1, 2, 3}):
            with (
                self.subTest(refused=refused),
                self.assertLogs("karyo.creature.aio", "ERROR"),
            ):
                disk, told = Moody(refused), []
                kernel = Kernel(Session(disk), "a", on_notice=told.append)

                async def tool(want, disk=disk):
                    return any(b"work" in row for _, _, row in disk.kept)

                works = [[ToolCall("a", "work", {})], ["Done."]] * 2
                self.begin(kernel, scripted(*works), tool)
                for _ in range(2):
                    over = kernel.put("Begin.")
                    while not over.done():
                        await asyncio.sleep(0)
                        kernel.commit_again()  # without the pause before the next try
                    self.assertEqual((await over, kernel.line[-2].content), ("ok", True))
                times = sum(isinstance(one, core.RowsNotCommitted) for one in told)
                self.assertEqual(times, len(refused))
                await kernel.close()

    async def test_a_disk_that_always_refuses(self):
        async def tool(want):
            began.append(want.name)
            return object()  # no content that can be kept is told by its text

        # The tool waits, and a stop ends the turn all the same.
        disk, began = Moody(range(1_000)), []
        kernel = Kernel(session := Session(disk), "a")
        self.begin(kernel, scripted([ToolCall("a", "work", {})]), tool)
        with self.assertLogs("karyo.creature.aio", "ERROR"):
            over = kernel.put("Begin.")
            while not kernel.open_calls:
                await asyncio.sleep(0)
            for _ in range(3):
                kernel.commit_again()
                await asyncio.sleep(0.01)
            self.assertEqual((began, over.done()), ([], False))
            kernel.stop()
            self.assertEqual((await over, began), ("stopped", []))
        with self.assertRaises(OSError):
            await kernel.close()
        # The name is free, and the next one goes on knowingly without the disk.
        kernel = Kernel(session, "a", skip_commits=True)
        self.begin(kernel, scripted([ToolCall("b", "work", {})], ["Done."]), tool)
        with self.assertLogs("karyo.creature.aio", "ERROR"):
            self.assertEqual(await kernel.put("Again."), "ok")
            await kernel.all_done()
        self.assertEqual((began, disk.kept), (["work"], []))
        self.assertIn("object", kernel.line[-2].content)
        self.assertIsInstance(kernel.commit_error, OSError)
        # Once there is room everything is saved.
        disk.refused = ()
        await kernel.close()
        read = Session(disk).resume_point("a").line
        self.assertEqual([one.content for one in read], [one.content for one in kernel.line])

    async def test_it_says_which_calls_are_open(self):
        kernel = Kernel()
        kernel.put("Look.")
        async for want in kernel:
            match want:
                case AskModel():
                    want.answer(ToolCall("a", "look", {}))
                    want.end()
                case MayCall():
                    want.run(background=True)
                case CallTool():
                    self.assertEqual(kernel.open_calls, [(want.call, "a", "look")])
                    want.done("green")
                    self.assertEqual(kernel.open_calls, [])
                    break
        kernel.kill()

    async def test_a_question_outlives_a_word_and_a_restart(self):
        session = Session(own := Own())

        async def bus(kernel, answers, asked):
            async for want in kernel:
                match want:
                    case AskModel():
                        for piece in next(answers):
                            want.answer(piece)
                        want.end()
                    case MayCall():
                        want.run()
                    case CallTool():
                        asked.set_result(want)

        async def opened(session, *answers, **how):
            kernel = Kernel(session, rerun=lambda run: run.name == "ask", **how)
            asked = asyncio.get_running_loop().create_future()
            way = asyncio.create_task(bus(kernel, iter(answers), asked))
            self.addCleanup(way.cancel)
            return kernel, asked

        kernel, asked = await opened(session, [ToolCall("a", "ask", "red?")], ["I still wait."])
        kernel.put("Paint it.")
        await asked
        await kernel.put("Are you there?")  # the question goes on in the background
        session.commit()
        kernel.kill()
        kernel, asked = await opened(Session(own), ["Red it is."])
        want = await asked
        self.assertEqual((want.name, want.args, want.id), ("ask", "red?", "a"))
        self.assertFalse(kernel.in_turn)
        want.done("red")
        await kernel.all_done()
        self.assertEqual(
            [one.content for one in kernel.line][-2:],
            ["[ask has ended] red", "Red it is."],
        )

    async def test_a_lost_call_wakes_the_agent_that_goes_on_by_itself(self):
        def started():
            machine = core.Core.open(session := Session(), "agent")
            machine.step(core.Event("Test it."))
            machine.step(
                core.ModelCalled(
                    1, ToolCall("a", "test", {}), core.Run("test", {}, background=True)
                )
            )
            machine.step(core.ModelDone(1))
            machine.writer.close()
            return session

        kernel = Kernel(started())
        want = await anext(kernel)
        self.assertIn("[test has ended] [cut off", want.messages[-1].content)
        self.assertEqual(want.messages[-1].how, "lost")  # the user has not stopped it
        kernel.kill()
        # Who opens it to read does not start it, and the next word tells of the test too.
        kernel = Kernel(started(), start=False)
        self.assertFalse(kernel.in_turn)
        kernel.put("Hello.")
        want = await anext(kernel)
        said = [one.content for one in want.messages[-2:]]
        self.assertEqual(sorted("test has ended" in one for one in said), [False, True])
        kernel.kill()

    async def test_an_answer_ends_once(self):
        kernel = Kernel()
        over = kernel.put("Look.")

        async def ends_and_breaks(want):
            want.answer("Done.")
            want.end()
            raise OSError("the line was closed")

        with self.assertNoLogs("karyo"):
            async for want in kernel:
                match want:
                    case AskModel():
                        want.start(ends_and_breaks(want))
                    case TurnOver(how):
                        break
            await kernel.all_done()
        self.assertEqual((how, await over, kernel.line[-1].content), ("ok", "ok", "Done."))

    async def test_a_dropped_line_is_asked_again_and_without_that_the_turn_says_so(self):
        class TransportError(Exception):
            """As httpx has it."""

        class Status(Exception):
            def __init__(self, code):
                self.status_code = code

        class Dropped(TransportError):
            pass

        late, told = Status(503), []
        tries = iter([ConnectionResetError(), late, Dropped(), Temporary("soon")])

        async def model(messages):
            self.assertEqual(len(messages), 1)
            yield "Hel"
            if (fault := next(tries, None)) is not None:
                raise fault
            yield "lo."

        kernel = Kernel(retry=Retry(first=0.001), on_notice=told.append)
        self.begin(kernel, model)
        with self.assertLogs("karyo.creature.aio", "WARNING"):
            self.assertEqual(await kernel.put("Hi."), "ok")
        self.assertEqual(kernel.last_answer, "Hello.")
        failures = [one for one in told if isinstance(one, RequestFailed)]
        self.assertEqual([one.again for one in failures], [0.001, 0.002, 0.004, 0.008])
        self.assertIs(failures[1].fault, late)
        # The screen takes away what stood there, each time before it hears why.
        kinds = [type(one) for one in told if isinstance(one, RequestFailed | AnswerTakenBack)]
        self.assertEqual(kinds, [AnswerTakenBack, RequestFailed] * 4)

        for fault, may_pass in [(late, True), (Status(401), False), (ValueError("no"), False)]:
            kernel = Kernel()
            turn = kernel.put("Hi.")
            async for want in kernel:
                match want:
                    case AskModel():
                        with self.assertLogs("karyo.creature.aio", "WARNING") as logs:
                            want.fail(fault)
                    case TurnOver("failed", why) as over:
                        break
            self.assertIs(over.fault, fault)
            # A fault of the program itself is written with its place.
            self.assertEqual(logs.records[0].exc_info is None, may_pass)
            self.assertEqual((await turn, kernel.last_answer), ("failed", None))
            self.assertIn(type(fault).__name__, why)
            self.assertEqual("`retry`" in why, may_pass)

    async def test_a_stop_says_what_goes_on_and_everything_is_stopped_with_one_call(self):
        async def model(messages):
            last = messages[-1]
            if last.content == "Look.":
                yield ToolCall("a", "search", {})
            else:
                yield f"{last.sender}: {last.how}"

        begins = asyncio.Event()

        async def search(want):
            begins.set()
            await asyncio.sleep(3600)

        kernel = Kernel()
        self.begin(kernel, model, search)
        kernel.put("Look.")
        await begins.wait()
        await kernel.put("Are you there?")
        (one,) = kernel.stop()
        self.assertEqual((one.id, one.name), ("a", "search"))
        kernel.stop("another")
        kernel.stop(99)
        self.assertEqual(kernel.stop(), [one])
        with self.assertRaises(TypeError):
            kernel.stop([one])
        kernel.stop_all()
        self.assertEqual(kernel.stop(), [])
        await kernel.all_done()
        self.assertEqual(len(kernel.line), 5)  # nobody was asked because of the end
        self.assertEqual(await kernel.put("And now?"), "ok")
        end = kernel.line[-3]
        self.assertEqual(
            (end.role, end.sender, end.how, end.call_id), ("user", "search", "stopped", "a")
        )
        self.assertEqual(kernel.last_answer, "None: None")

    async def test_what_a_tool_says_after_a_stop_is_how_far_it_came(self):
        async def says(want):
            try:
                begins.set()
                await asyncio.sleep(3600)
            except asyncio.CancelledError:
                if want.name in ("returns", "ends"):
                    return "97 of 200 files" if want.name == "returns" else None
                if want.name == "raises":
                    raise ValueError("97 of 200 files") from None
                raise

        halfway = "[stopped while it ran: it may have done some of its work]"
        for name, content in [
            ("returns", "97 of 200 files"),
            ("raises", "ValueError: 97 of 200 files"),
            ("nothing", halfway),
            ("ends", halfway),
        ]:
            begins, kernel = asyncio.Event(), Kernel()
            self.begin(kernel, scripted([ToolCall("a", name, {})]), says)
            turn = kernel.put("Look.")
            await begins.wait()
            with self.assertNoLogs("karyo"):
                kernel.stop()
                self.assertEqual(await turn, "stopped")
                await kernel.all_done()
            end = kernel.line[-1]
            with self.subTest(name=name):
                self.assertEqual((end.content, end.how), (content, "stopped"))
            kernel.kill()

    async def test_a_call_is_stopped_by_whatever_names_it(self):
        async def search(want):
            begins.set_result(want)
            await asyncio.sleep(3600)

        for named in (lambda want, one: one, lambda want, one: want, lambda want, one: one.id):
            begins = asyncio.get_running_loop().create_future()
            kernel = Kernel()
            self.begin(kernel, scripted([ToolCall("a", "search", {})], ["Well."]), search)
            turn = kernel.put("Look.")
            want = await begins
            kernel.stop(named(want, kernel.open_calls[0]))
            self.assertEqual((await turn, kernel.line[-2].how), ("ok", "stopped"))
            kernel.kill()

    async def test_the_short_way_to_the_tools_holds_whatever_the_model_writes(self):
        async def look(at):
            return f"{at} is there"

        def add(a, b=1):
            return a + b

        calls = [
            ("look", {"at": "the door"}, "the door is there", "ok"),
            ("add", {"a": 2}, 3, "ok"),
            ("lok", {}, "there is no tool 'lok'; there are: look, add", "error"),
            ("look", {"in": "it"}, "unexpected keyword argument 'in'", "error"),
            ("look", "the door", "the arguments of look have no names", "error"),
            ("add", None, "missing 1 required positional argument", "error"),
        ]
        wrote = [ToolCall(str(at), name, args) for at, (name, args, *_) in enumerate(calls)]
        model, told = scripted(wrote, ["Well."]), []
        kernel = Kernel(on_notice=told.append)
        turn = kernel.put("Look.")
        with self.assertLogs("karyo.creature.aio", "WARNING") as logs:
            async for want in kernel:
                match want:
                    case AskModel(messages):
                        want.start(want.answer_all(model(messages)))
                    case MayCall():
                        with self.assertRaises(TypeError):
                            want.start("yes")
                        want.start(want.run)
                    case CallTool():
                        want.start({"look": look, "add": add})
                    case TurnOver():
                        break
        self.assertEqual(await turn, "ok")
        answers = {one.tool_call_id: one for one in kernel.line if one.role == "tool"}
        for at, (name, args, says, how) in enumerate(calls):
            with self.subTest(name=name, args=args):
                self.assertEqual(answers[str(at)].how, how)
                self.assertIn(str(says), str(answers[str(at)].content))
        # Whoever runs the program hears of it, and not the model alone.
        failed = [one for one in told if isinstance(one, WorkFailed)]
        names = sorted(one.what.removeprefix("the tool ") for one in failed)
        self.assertEqual(names, ["add", "lok", "look", "look"])
        self.assertEqual({type(one.fault) for one in failed}, {LookupError, TypeError})
        self.assertEqual(len(logs.records), 4)

    async def test_a_model_that_breaks_fails_the_turn_and_not_the_native(self):
        async def model(messages):
            if len(messages) == 1:
                raise ConnectionError("nobody there")
            yield "Here."

        kernel = Kernel()
        self.begin(kernel, model)
        with self.assertLogs("karyo.creature.aio", "WARNING"):
            self.assertEqual(await kernel.put("one"), "failed")
        self.assertEqual(await kernel.put("two"), "ok")

    def test_a_content_may_be_an_object_of_your_own(self):
        class Said:
            def __init__(self, text):
                self.text = text

            def __content__(self):
                return {"text": self.text}

        said, storage = Said("hello"), MemoryStorage()
        session = Session(storage)
        kernel = core.Core(writer=session.writer("me"))
        kernel.start()
        wants = kernel.step(core.Event(said))
        asked = next(one for one in wants if isinstance(one, core.AskModel))
        self.assertIs(asked.line[0].content, said)
        session.commit()
        read = Session(storage).resume_point("me").line
        self.assertEqual(read[0].content, {"text": "hello"})
        with self.assertRaisesRegex(ValueError, "__content__"):
            kernel.step(core.Event(object()))


if __name__ == "__main__":
    unittest.main()

"""What docs/host.md says about late, missing and wrong answers."""

import re
import unittest
from pathlib import Path

from karyo import creature
from karyo.creature.core import (
    AskModel,
    CallDecided,
    CallTool,
    CallWaits,
    Cancel,
    ChooseEvents,
    ComposeMessages,
    Core,
    Event,
    EventsChosen,
    EventSettled,
    LineSwitched,
    MayCall,
    MessagesComposed,
    Misuse,
    ModelCalled,
    ModelDone,
    ModelFailed,
    ModelNotAsked,
    ModelSaid,
    Run,
    StopTurn,
    SwitchLine,
    ToolCall,
    ToolResult,
    TurnBegan,
    TurnOver,
    TurnWrappedUp,
    WaitForModel,
    WrapUpTurn,
)

LOOK = ToolCall("a", "look", {})
RUNS = Run("look", {})


# Written like names of Karyo in the docs, and none of its names in Python.
FOREIGN = {
    "KohakuTerrarium",
    "KohakuVault",
    "MessagePack",
    "TypeScript",
    "WebAssembly",
    "JavaScript",
    "PageStorage",
}


def kinds(wants):
    return [type(want) for want in wants]


class Words(unittest.TestCase):
    def test_every_name_in_the_docs_is_there(self):
        root = Path(__file__).parents[2]
        for page in ("docs/host.md", "docs/choices.md", "README.md"):
            text = (root / page).read_text("utf-8")
            # Programs in other languages name what is theirs.
            text = re.sub(r"(?ms)^```(?!python)\w+$.*?^```$", "", text)
            text = re.sub(r"\w+::\w+", "", text)
            names = set(re.findall(r"\b[A-Z][a-z]+(?:[A-Z][a-z]+)+\b", text)) - FOREIGN
            missing = {
                name
                for name in names
                if not hasattr(creature, name) and not hasattr(creature.core, name)
            }
            self.assertEqual((missing, len(names) > 4), (set(), True), page)


class Host(unittest.TestCase):
    def setUp(self):
        self.machine = Core()
        self.machine.step(Event("Look."))

    def test_what_is_over_is_ignored(self):
        self.machine.step(ModelCalled(1, LOOK, RUNS), ModelDone(1))
        self.assertEqual(kinds(self.machine.step(ToolResult(1, "green"))), [AskModel])
        before = [one.content for one in self.machine.line]
        late = [
            ToolResult(1, "red"),
            ModelSaid(1, "late"),
            ModelDone(1),
            ModelFailed(1),
            ModelNotAsked(1),
            TurnWrappedUp(1),
        ]
        self.assertEqual(self.machine.step(*late), [])
        self.assertEqual([one.content for one in self.machine.line], before)

    def test_a_question_is_decided_once(self):
        may = self.machine.step(ModelCalled(1, LOOK))[0]
        self.assertIsInstance(may, MayCall)
        self.assertEqual(
            self.machine.step(ModelSaid(1, "And "), ModelDone(1)),
            [],
            "it waits for that",
        )
        self.assertEqual(kinds(self.machine.step(CallDecided(may.question, RUNS))), [CallTool])
        self.assertEqual(self.machine.step(CallDecided(may.question, RUNS)), [])

    def test_what_never_was_is_a_misuse(self):
        self.machine.step(ModelCalled(1, LOOK, RUNS))
        for wrong in (
            ModelSaid(7, "x"),
            ToolResult(7, "x"),
            CallDecided(7, RUNS),
            ModelCalled(1, LOOK, RUNS),
        ):
            with self.subTest(wrong=wrong), self.assertRaises(Misuse):
                self.machine.step(wrong)

    def test_an_event_that_says_nothing_asks_nobody(self):
        machine = Core(compose=True)
        ticket = machine.step(Event("  "))[0].ticket
        wants = machine.step(MessagesComposed(ticket, [], drop_events=True))
        self.assertEqual(kinds(wants)[:2], [TurnBegan, TurnOver])
        self.assertEqual(len(machine.line), 0)

    def test_an_event_that_says_nothing_has_the_model_asked_when_the_host_wants_it(self):
        for ask, wants in ((False, [TurnBegan, WrapUpTurn]), (True, [TurnBegan, AskModel])):
            machine = Core(compose=True, wrap_up=True)
            write = machine.step(Event(""))[0]
            answer = MessagesComposed(write.ticket, [], drop_events=True, ask_anyway=ask)
            self.assertEqual(kinds(machine.step(answer)), wants)

    def test_what_came_while_the_messages_were_written_stands_in_them(self):
        machine = Core(compose=True, choose=True)
        asked = machine.step(Event("One.", tag="first"))[0]
        write = machine.step(EventsChosen(asked.ticket, [asked.events[0].event]))[0]
        machine.step(Event("Two.", tag="late"))
        wants = machine.step(MessagesComposed(write.ticket, ["One. Two."], also=["late"]))
        self.assertEqual(kinds(wants), [TurnBegan, AskModel])
        self.assertEqual(machine.waiting_events, [])
        settled = [
            one.tag for one in machine.step(StopTurn(), ModelDone(1)) if type(one) is EventSettled
        ]
        self.assertEqual(settled, ["first", "late"])

    def test_the_ends_of_calls_in_the_text_make_one_message(self):
        machine = Core(compose=True)
        ticket = machine.step(Event("Look."))[0].ticket
        machine.step(MessagesComposed(ticket, ["Look."]))
        in_text = ToolCall("", "look", {})
        wants = machine.step(
            ModelSaid(1, "[look][look]"),
            ModelCalled(1, in_text, RUNS),
            ModelCalled(1, in_text, RUNS),
            ModelDone(1),
        )
        first, second = (want.call for want in wants)
        machine.step(ToolResult(first, "green"))
        (told,) = machine.step(ToolResult(second, "red"))
        self.assertEqual(
            [(one.call, one.content) for one in told.events], [(first, "green"), (second, "red")]
        )
        wants = machine.step(MessagesComposed(told.ticket, ["green, then red"]))
        self.assertEqual(kinds(wants), [AskModel])
        self.assertEqual(
            [(one.role, one.content, len(one.calls)) for one in machine.line],
            [
                ("user", "Look.", 0),
                ("assistant", "[look][look]", 0),
                ("user", "green, then red", 0),
            ],
        )

    def test_a_changed_message_is_still_the_same(self):
        asked = self.machine.line
        shorter = asked[0].changed(content="L.")
        self.assertTrue(shorter.is_same(asked[0]))
        wants = self.machine.step(SwitchLine(asked.grow(shorter)))
        self.assertEqual(kinds(wants), [LineSwitched], "the request goes on")
        self.assertEqual(self.machine.line[0].content, "L.")
        self.machine.step(ModelCalled(1, LOOK, RUNS), ModelDone(1))
        with self.assertRaises(ValueError):
            self.machine.line[1].changed(calls=[ToolCall("b", "look", {})])

    def test_what_stood_before_a_misuse_holds(self):
        machine = Core()
        with self.assertRaises(Misuse) as raised:
            machine.step(Event("Look."), ToolResult(7, "x"))
        self.assertEqual(kinds(raised.exception.wants), [TurnBegan, AskModel])

    def test_nothing_begins_before_a_stopped_call_has_its_result(self):
        self.machine.step(ModelCalled(1, LOOK, RUNS), ModelDone(1))
        self.assertIn(Cancel, kinds(self.machine.step(StopTurn())))
        self.assertNotIn(AskModel, kinds(self.machine.step(Event("Hello."))))
        self.assertIn(
            AskModel,
            kinds(self.machine.step(ToolResult(1, "it goes on", "ignored_stop"))),
        )
        self.assertEqual(self.machine.step(ToolResult(1, "done after all")), [])

    def test_a_turn_waits_for_the_words_and_for_its_end(self):
        machine = Core(compose=True, wrap_up=True, wait=True)
        write = machine.step(Event("Look."))[0]
        self.assertIsInstance(write, ComposeMessages)
        with self.assertRaises(Misuse):
            machine.step(MessagesComposed(write.ticket, [], []))
        self.assertIn(AskModel, kinds(machine.step(MessagesComposed(write.ticket, ["Look."], []))))
        self.assertEqual(kinds(machine.step(ModelFailed(1, temporary=True))), [WaitForModel])
        # Words of a person end the wait for the service.
        self.assertEqual(kinds(machine.step(Event("Hello."))), [Cancel, ComposeMessages])
        write = 2
        self.assertIn(AskModel, kinds(machine.step(MessagesComposed(write, ["Hello."], []))))
        finish = machine.step(ModelDone(2))[0]
        self.assertIsInstance(finish, WrapUpTurn)
        self.assertEqual(machine.step(Event("And now?")), [])
        self.assertIn(ComposeMessages, kinds(machine.step(TurnWrappedUp(finish.ticket))))

    def test_a_turn_takes_what_the_host_chooses(self):
        machine = Core(choose=True)
        asked = machine.step(Event("Look.", tag="first"), Event("Go.", "timer", kind="other"))[0]
        self.assertIsInstance(asked, ChooseEvents)
        first, second = asked.events
        self.assertEqual((asked.at, first.tag, first.content), ("idle", "first", "Look."))
        self.assertEqual((second.sender, second.kind, second.when), ("timer", "other", "shared"))
        with self.assertRaises(Misuse):
            machine.step(EventsChosen(asked.ticket, [second.event + 1]))
        begun = machine.step(EventsChosen(asked.ticket, [second.event]))
        self.assertEqual(kinds(begun), [TurnBegan, AskModel])
        end = machine.step(ModelDone(1))[0]
        self.assertEqual((end.at, [one.tag for one in end.events]), ("end", ["first"]))
        self.assertIn(TurnOver, kinds(machine.step(EventsChosen(end.ticket))))

    def test_a_call_waits_for_those_that_it_names(self):
        other = ToolCall("b", "look", {})
        with self.assertRaises(Misuse):
            self.machine.step(ModelCalled(1, LOOK, Run("look", {}, after=["b"])))
        self.machine.step(ModelCalled(1, LOOK, RUNS))
        wants = self.machine.step(ModelCalled(1, other, Run("look", {}, after=["a"])))
        self.assertEqual(kinds(wants), [CallWaits])
        self.assertEqual(kinds(self.machine.step(ToolResult(1, "green"))), [CallTool])


if __name__ == "__main__":
    unittest.main()

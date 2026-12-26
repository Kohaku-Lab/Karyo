"""The courses that every door has to pass, through the objects of Python."""

import json
import unittest
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path

from karyo.creature import Message, Session, ToolCall, core

FOLDER = Path(__file__).parents[2] / "courses"
spec = spec_from_file_location("pack_of_courses", FOLDER / "pack.py")
spec.loader.exec_module(packing := module_from_spec(spec))


class Given:
    """A storage with the rows that a course has; the format of the rows is the one numbered 0."""

    def __init__(self, rows):
        real_bytes = packing.unpack(packing.pack(rows))
        self.kept = {row["no"]: (row["name"], row["bytes"]) for row in real_bytes}

    def write(self, rows, states):
        self.kept |= {no: (name, row) for no, name, row in rows}
        self.kept |= {0: (name, state) for name, _, state in states}

    def rows(self, after):
        return [(no, *self.kept[no]) for no in sorted(self.kept) if no > after]

    def state(self, name, key):
        return self.kept.get(0, (None, None))[1]


def real(one):
    """JSON with ``$bytes`` as what it stands for."""
    if isinstance(one, list):
        return [real(item) for item in one]
    if isinstance(one, dict):
        if "$bytes" in one:
            return bytes.fromhex(one["$bytes"])
        return {name: real(value) for name, value in one.items()}
    return one


def class_of(kind):
    return getattr(core, "".join(part.title() for part in kind.split("_")))


def decision(one, wrote):
    """What a run does not say is as the model wrote it."""
    if "refuse" in one:
        return core.Refuse(one["refuse"])
    return core.Run(**{"name": wrote.name, "args": wrote.args, **one["run"]})


def message(one):
    blocks, calls = one.get("blocks"), [ToolCall(**call) for call in one.get("calls", ())]
    if blocks is None:
        return Message(one["role"], one.get("content"), calls, one.get("tool_call_id"))
    parts, said = [], [tuple(block) for block in blocks]
    for at in range(len(calls) + 1):
        parts += [content for before, content in said if before == at] + calls[at : at + 1]
    return Message(one["role"], blocks=parts)


def piece(one):
    return slice(one[0], *one[1:] or [None]) if isinstance(one, list) else message(one)


def shown(one):
    """An object as the map that the other doors have."""
    if isinstance(one, (list, tuple)):
        return [shown(item) for item in one]
    if isinstance(one, dict):
        return {name: shown(value) for name, value in one.items()}
    fields = getattr(type(one), "__match_args__", None)
    if fields is None:
        return one
    found = {name: shown(getattr(one, name)) for name in fields}
    if found.get("after") == []:
        del found["after"]
    return {name: value for name, value in found.items() if value is not None or name == "args"}


def messages(line):
    found = []
    for one in line:
        said = {"role": one.role}
        parts, before = [], 0
        for part in one.blocks:
            if isinstance(part, ToolCall):
                before += 1
            else:
                parts.append([before, part])
        if len(parts) == 1 and parts[0][0] == 0:
            said["content"] = parts[0][1]
        elif parts:
            said["blocks"] = parts
        names = ("calls", "call_rows", "tool_call_id", "source_rows", "sender", "how", "call_id")
        for name in names:
            if value := getattr(one, name):
                said[name] = shown(value)
        found.append(said)
    return found


class Run:
    """One course. ``Core`` stands for the calls of the other doors."""

    def __init__(self):
        self.core = self.session = self.point = None
        self.line_no, self.options, self.asked = 1, {}, {}

    def open(self, options):
        options = dict(options or {})
        self.line_no, self.session, self.point = 1, None, None
        name = options.pop("name", "agent")
        if (rows := options.pop("rows", None)) is not None:
            self.session = Session(Given(rows))
            self.point = self.session.resume_point(name)
            options["writer"] = self.session.writer(name)
        self.options = options

    def made(self):
        if self.core is None:
            options = dict(self.options)
            self.core = core.Core(self.point, options.pop("writer", None), **options)
        return self.core

    def start(self, how):
        how = how or {}
        if self.point is not None:
            for one in self.point.open_calls:
                one.rerun = one.row in how.get("rerun", ())
            for one in self.point.unread_events:
                one.tag = dict(how.get("tags", ())).get(one.row)
        return self.wants(self.made().start())

    def input(self, one):
        one = dict(one)
        kind = class_of(one.pop("type"))
        if "tool_call" in one:
            one["tool_call"] = ToolCall(**one["tool_call"])
        if "decision" in one:
            wrote = one.get("tool_call") or self.asked[one["question"]]
            one["decision"] = decision(one["decision"], wrote)
        if kind is core.SwitchLine:
            line = self.made().line
            if one.get("line", self.line_no) != self.line_no:
                return None  # who has the line itself cannot name one that was left
            pieces = map(piece, one["pieces"])
            return core.SwitchLine(line.grow(*pieces))
        return kind(**{name: one[name] for name in one if name in kind.__match_args__})

    def step(self, inputs):
        inputs = [one for one in map(self.input, inputs) if one is not None]
        for one in inputs:
            if isinstance(one, core.RowsCommitted):
                self.session.commit()
        return self.wants(self.made().step(*inputs))

    def wants(self, wants):
        found = []
        for want in wants:
            kind = "".join("_" * c.isupper() + c.lower() for c in type(want).__name__)[1:]
            one = {"type": kind, **shown(want)}
            match want:
                case core.MayCall(question=question, tool_call=call):
                    self.asked[question] = call
                case core.LineSwitched():
                    self.line_no += 1
                    one["line"] = self.line_no
                case core.EventSettled(tag=None):
                    continue
                case core.AskModel(line=line):
                    one["line"], one["messages"] = self.line_no, messages(line)
            found.append(one)
        return found

    def look(self):
        machine = self.made()
        names = ("call", "id", "name")
        return {
            "type": "state",
            "in_turn": machine.in_turn,
            "line": self.line_no,
            "messages": messages(machine.line),
            "open_calls": [dict(zip(names, one, strict=True)) for one in machine.open_calls],
            "waiting_events": [tag for tag in machine.waiting_events if tag is not None],
        }


def without_rows(out):
    """A want of rows as Python has it: the rows are in its own session."""
    if not isinstance(out, list):
        return out
    return [{name: value for name, value in one.items() if name != "rows"} for one in out]


class Courses(unittest.TestCase):
    def test_it_answers_as_the_courses_say(self):
        steps = 0
        for path in sorted(FOLDER.glob("*.json")):
            run = Run()
            for at, step in enumerate(json.loads(path.read_text("utf-8"))["steps"]):
                what, given = next(iter(step.items()))
                given, fails, expected = (
                    real(given),
                    step.get("fails"),
                    real(step.get("out")),
                )
                with self.subTest(path.stem, step=at):
                    if fails == "unreadable":
                        continue  # objects cannot be written wrongly
                    if what == "open":
                        run.core = None
                        run.open(given)
                    elif fails == "misuse" and what == "start":
                        continue
                    elif fails == "misuse":
                        with self.assertRaises(core.Misuse) as raised:
                            run.step(given)
                        self.assertEqual(run.wants(raised.exception.wants), expected)
                        self.assertEqual(raised.exception.at, step["at"])
                    elif what == "look":
                        self.assertEqual(run.look(), expected)
                    else:
                        out = run.start(given) if what == "start" else run.step(given)
                        self.assertEqual(out, without_rows(expected))
                    steps += 1
        self.assertGreater(steps, 100)


if __name__ == "__main__":
    unittest.main()

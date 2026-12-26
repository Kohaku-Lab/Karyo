"""MessagePack as docs/format.md has it, and JSON text for people.

    python courses/pack.py show FILE      a packed value as JSON
    python courses/pack.py pack FILE      a JSON file as MessagePack, to standard output
    python courses/pack.py courses FILE   all courses in one file, for a test that reads no JSON

In JSON, bytes are {"$bytes": "00ff"}, and bytes that hold a packed value are {"$packed": value}.
"""

import json
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
STATUS = {None: 0, "misuse": 1, "unreadable": 2}


def _head(length, tiny, below, one, two):
    if length < below:
        return bytes([tiny + length])
    if one and length < 0x100:
        return bytes([one, length])
    if length < 0x10000:
        return struct.pack(">BH", two, length)
    return struct.pack(">BI", two + 1, length)


def _number(value):
    if value >= 0:
        for mark, form, end in (
            (0xCC, "B", 8),
            (0xCD, "H", 16),
            (0xCE, "I", 32),
            (0xCF, "Q", 64),
        ):
            if value < 0x80:
                return bytes([value])
            if value < 1 << end:
                return struct.pack(f">B{form}", mark, value)
    for mark, form, end in (
        (0xD0, "b", 7),
        (0xD1, "h", 15),
        (0xD2, "i", 31),
        (0xD3, "q", 63),
    ):
        if value >= -0x20:
            return struct.pack(">b", value)
        if value >= -(1 << end):
            return struct.pack(f">B{form}", mark, value)
    raise ValueError(f"{value} is too large")


def pack(value):
    match value:
        case None:
            return b"\xc0"
        case bool():
            return b"\xc3" if value else b"\xc2"
        case int():
            return _number(value)
        case float():
            return struct.pack(">Bd", 0xCB, value)
        case str():
            said = value.encode()
            return _head(len(said), 0xA0, 32, 0xD9, 0xDA) + said
        case bytes():
            return _head(len(value), 0, 0, 0xC4, 0xC5) + value
        case list():
            return _head(len(value), 0x90, 16, None, 0xDC) + b"".join(map(pack, value))
        case {"$bytes": text}:
            return pack(bytes.fromhex(text))
        case {"$packed": inside}:
            return pack(pack(inside))
        case dict():
            pairs = b"".join(pack(name) + pack(one) for name, one in value.items())
            return _head(len(value), 0x80, 16, None, 0xDE) + pairs
    raise TypeError(type(value).__name__)


NUMBERS = dict(zip([0xCA, 0xCB, *range(0xCC, 0xD4)], "fdBHIQbhiq", strict=True))


def _length(data, at, step):
    form = ">" + "BHI"[step]
    return struct.unpack_from(form, data, at)[0], at + struct.calcsize(form)


def _value(data, at):
    mark, at = data[at], at + 1
    if mark < 0x80 or mark >= 0xE0:
        return (mark if mark < 0x80 else mark - 0x100), at
    if mark in (0xC0, 0xC2, 0xC3):
        return {0xC0: None, 0xC2: False, 0xC3: True}[mark], at
    if mark in NUMBERS:
        form = ">" + NUMBERS[mark]
        return struct.unpack_from(form, data, at)[0], at + struct.calcsize(form)
    if mark < 0x90 or mark in (0xDE, 0xDF):
        count, at = (mark & 15, at) if mark < 0x90 else _length(data, at, mark - 0xDD)
        found = {}
        for _ in range(count):
            name, at = _value(data, at)
            found[name], at = _value(data, at)
        return found, at
    if mark < 0xA0 or mark in (0xDC, 0xDD):
        count, at = (mark & 15, at) if mark < 0xA0 else _length(data, at, mark - 0xDB)
        found = []
        for _ in range(count):
            one, at = _value(data, at)
            found.append(one)
        return found, at
    if mark < 0xC0 or 0xD9 <= mark <= 0xDB:
        length, at = (mark & 31, at) if mark < 0xC0 else _length(data, at, mark - 0xD9)
        return data[at : at + length].decode(), at + length
    if 0xC4 <= mark <= 0xC6:
        length, at = _length(data, at, mark - 0xC4)
        return bytes(data[at : at + length]), at + length
    raise ValueError(f"the mark {mark:#x} is of a kind that the format does not use")


def unpack(data):
    value, at = _value(data, 0)
    if at != len(data):
        raise ValueError("something stands behind the value")
    return value


def for_people(value):
    """The same without bytes, for JSON."""
    match value:
        case bytes():
            try:
                inside = unpack(value)
            except (ValueError, IndexError, struct.error):
                inside = None
            if isinstance(inside, dict):
                return {"$packed": for_people(inside)}
            return {"$bytes": value.hex()}
        case list():
            return [for_people(one) for one in value]
        case dict():
            return {str(name): for_people(one) for name, one in value.items()}
    return value


def courses():
    # Those of `loop` are for the doors that take bytes.
    for path in sorted([*HERE.glob("*.json"), *HERE.glob("loop/*.json")]):
        yield path.stem, json.loads(path.read_text("utf-8"))


def steps(course):
    """What is called, with which bytes, how it ends, at which input, and which bytes come out."""
    for step in course["steps"]:
        (name, given), *_ = step.items()
        given = b"" if given is None else pack(given)
        out = pack(step["out"]) if "out" in step else b""
        yield name, given, step.get("fails"), step.get("at"), out


def one_file():
    """For each call: a letter, the status, which input failed (255: none), and the two rows of
    bytes, each behind its length.

    A letter: o open, s start, t step, l look. Lengths have four bytes, the smallest first.
    """
    letters = {"open": b"o", "start": b"s", "step": b"t", "look": b"l"}
    for _, course in courses():
        for name, given, fails, at, out in steps(course):
            yield letters[name] + bytes([STATUS[fails], 255 if at is None else at])
            for part in (given, out):
                yield struct.pack("<I", len(part)) + part


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["show", name]:
            value = for_people(unpack(Path(name).read_bytes()))
            print(json.dumps(value, ensure_ascii=False, indent=2))
        case ["pack", name]:
            sys.stdout.buffer.write(pack(json.loads(Path(name).read_text("utf-8"))))
        case ["courses", name]:
            Path(name).write_bytes(b"".join(one_file()))
        case _:
            sys.exit(__doc__)

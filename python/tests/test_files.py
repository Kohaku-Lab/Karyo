"""A session in one file, which Rust, Python and Node write alike. See docs/format.md."""

import asyncio
import json
import os
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path

from karyo.creature import (
    AskModel,
    FileStorage,
    Kernel,
    MayCall,
    Session,
    ToolCall,
    TurnOver,
    VaultStorage,
)

COURSES = Path(__file__).parents[2] / "courses"
FILES = COURSES / "files"
spec = spec_from_file_location("pack_of_files", COURSES / "pack.py")
spec.loader.exec_module(packing := module_from_spec(spec))


def file_of(batches):
    """The bytes of a file as docs/format.md describes them, written a second time."""
    whole = b"karyo\0" + struct.pack("<H", 1)
    for batch in batches:
        packed = packing.pack(batch)
        head = struct.pack("<IIQI", len(packed), 0, len(whole), zlib.crc32(packed))
        whole += head + struct.pack("<I", zlib.crc32(head)) + packed
    return whole


def real(one):
    if isinstance(one, list):
        return [real(item) for item in one]
    return bytes.fromhex(one["$bytes"]) if isinstance(one, dict) else one


async def talk(kernel):
    """The conversation that the files in ``courses/files`` have."""
    over = kernel.put("Dig a hole.")
    async for want in kernel:
        match want:
            case AskModel(messages) if len(messages) == 1:
                want.answer("With pleasure. ")
                want.answer(ToolCall("a", "dig", {"deep": 2, "wide": 0.5}))
                want.end()
            case AskModel():
                want.answer("There it is: 洞.")
                want.end()
            case MayCall():
                want.run()
            case TurnOver():
                break
            case _:
                want.done(["a hole", None, True, -7, 2**40])
    return await over


class Files(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "session"

    def test_the_bytes_are_those_of_the_description(self):
        course = json.loads((FILES / "bytes.json").read_text("utf-8"))
        batches, whole = real(course["batches"]), bytes.fromhex(course["file"])
        self.assertEqual(file_of(batches).hex(), whole.hex())
        storage = FileStorage(self.path)
        for batch in batches:
            rows = [tuple(one) for one in batch if isinstance(one[0], int)]
            storage.write(rows, [tuple(one) for one in batch if isinstance(one[0], str)])
        self.assertEqual(self.path.read_bytes().hex(), whole.hex())
        storage = FileStorage(self.path)
        found = [
            [one.hex() if isinstance(one, bytes) else one for one in row] for row in storage.rows()
        ]
        self.assertEqual(found, course["rows"])
        self.assertEqual(storage.state("", "format").hex(), course["format"])

    def test_the_files_of_all_languages_go_on_here(self):
        lines = []
        for language in ("rust", "python", "node"):
            self.path.write_bytes((FILES / f"{language}.karyo").read_bytes())
            session = Session(FileStorage(self.path))
            lines.append([(one.role, one.content) for one in session.resume_point("agent").line])

            async def again(session=session):
                kernel = Kernel(session)
                self.assertEqual(await talk_on(kernel), "ok")
                await kernel.close()

            asyncio.run(again())
            read = Session(FileStorage(self.path)).resume_point("agent").line
            self.assertEqual([one.content for one in read][-2:], ["And now?", "Rest."])
        self.assertEqual(lines[0], lines[1])
        self.assertEqual(lines[0], lines[2])
        self.assertEqual(lines[0][2], ("tool", ["a hole", None, True, -7, 2**40]))

    def test_what_was_committed_is_there_when_the_program_is_killed(self):
        program = """
import sys
from karyo.creature import FileStorage, Session
session = Session(FileStorage(sys.argv[1]))
writer = session.writer("a")
while True:
    writer.write("note", text="x" * 500)
    print(session.commit(), flush=True)
"""
        command = [sys.executable, "-c", program, str(self.path)]
        with subprocess.Popen(command, stdout=subprocess.PIPE, text=True) as running:
            seen = [int(running.stdout.readline()) for _ in range(50)]
            running.kill()
            seen += [int(line) for line in running.stdout if line.endswith("\n")]
        numbers = [row["row"] for row in Session(FileStorage(self.path)).rows()]
        self.assertEqual(numbers, list(range(1, len(numbers) + 1)))
        self.assertGreaterEqual(len(numbers), seen[-1])

    def test_a_second_program_is_refused_until_the_first_was_killed(self):
        program = """
import os, sys
from karyo.creature import FileStorage, Session
writer = Session(FileStorage(sys.argv[1])).writer("a")
writer.write("note")
writer.commit()
print(os.getpid(), flush=True)
sys.stdin.read()
"""
        command = [sys.executable, "-c", program, str(self.path)]
        pipes = {"stdin": subprocess.PIPE, "stdout": subprocess.PIPE}
        with subprocess.Popen(command, **pipes) as running:
            number = int(running.stdout.readline())
            session = Session(FileStorage(self.path))  # whoever only reads disturbs nobody
            self.assertEqual(session.names(), ["a"])
            with self.assertRaisesRegex(OSError, f"process {number} .* has it open"):
                session.writer("b")
            running.kill()
        writer = session.writer("b")
        with self.assertRaisesRegex(OSError, "this program has it open already"):
            Session(FileStorage(self.path)).writer("a")
        writer.close()
        Session(FileStorage(self.path)).writer("a").close()
        self.assertEqual([one.name for one in self.path.parent.iterdir()], [self.path.name])

    def test_a_vault_takes_no_rows_of_two_programs(self):
        def session():
            return Session(VaultStorage(self.path))

        late, one = session(), session()
        writer = one.writer("a")
        writer.write("note", text="first")
        writer.commit()
        with self.assertRaisesRegex(OSError, "this program has it open already"):
            late.writer("a")
        self.assertEqual(len(session().rows()), 1)  # whoever only reads disturbs nobody
        writer.close()
        with self.assertRaisesRegex(OSError, "open it again"):
            late.writer("a")
        with_both = session().writer("a")
        with_both.write("note", text="second")
        with_both.commit()
        with_both.close()
        self.assertEqual([row["text"] for row in session().rows()], ["first", "second"])
        # A program with a lock of its own, which may be the very file that Karyo would take.
        own = self.path.with_name(self.path.name + ".lock")
        own.write_text("mine")
        kept = Session(VaultStorage(self.path, lock=False)).writer("a")
        kept.write("note", text="third")
        kept.commit()
        kept.close()
        self.assertEqual((own.read_text(), len(session().rows())), ("mine", 3))
        Session(VaultStorage(":memory:")).writer("a").close()
        self.assertEqual(list(Path.cwd().glob("*memory*")), [])

    def test_a_disk_without_room(self):
        # The disk takes a part of the bytes, or none, and nothing of the batch stays.
        program = """
import sys
from karyo.creature import FileStorage
path, room = sys.argv[1], None
storage = FileStorage(path)
storage.write([(1, "a", b"one")], [("", "format", b"f")])
before = open(path, "rb").read()
if sys.platform == "win32":
    import msvcrt
    other = open(path, "rb+")
    other.seek(len(before) + 50)
    msvcrt.locking(other.fileno(), msvcrt.LK_NBLCK, 10)
    free = other.close
else:
    import resource
    limit = resource.getrlimit(resource.RLIMIT_FSIZE)
    resource.setrlimit(resource.RLIMIT_FSIZE, (len(before) + 50, limit[1]))
    free = lambda: resource.setrlimit(resource.RLIMIT_FSIZE, limit)
for _ in range(2):
    try:
        storage.write([(2, "a", b"two" * 100)], [])
    except OSError as why:
        assert path in str(why), why
    else:
        raise SystemExit("it was not refused")
free()
assert open(path, "rb").read() == before
storage.write([(2, "a", b"two" * 100)], [])
storage.write([(3, "a", b"three")], [])
assert [no for no, *_ in FileStorage(path).rows()] == [1, 2, 3]
"""
        command = [sys.executable, "-c", program, str(self.path)]
        done = subprocess.run(command, capture_output=True, text=True, check=False)
        self.assertEqual((done.returncode, done.stderr), (0, ""))

    def test_a_file_that_is_none_and_one_that_another_writes(self):
        self.path.write_bytes(b"karyo\0" + struct.pack("<H", 2) + b"more")
        with self.assertRaisesRegex(OSError, "later Karyo, in version 2"):
            FileStorage(self.path)
        self.path.unlink()
        one = Session(FileStorage(self.path))
        one.writer("a").write("note")
        one.commit()
        other = Session(FileStorage(self.path))
        one.writer("b").write("note")
        one.commit()
        with self.assertRaisesRegex(OSError, "another program"):
            other.writer("c")


async def talk_on(kernel):
    over = kernel.put("And now?")
    async for want in kernel:
        match want:
            case AskModel():
                want.answer("Rest.")
                want.end()
            case TurnOver():
                break
    return await over


def record():
    """Write ``bytes.json`` and ``python.karyo`` anew."""
    batches = [
        [["", "format", b"\x82\x01"], [1, "ann", b"first"]],
        [[2, "ann", bytes(range(40))], [130, "bob \u6d1e", b""], [70000, "ann", b"x" * 300]],
        [[2, "ann", b"the later one counts"]],
    ]
    rows = [
        [1, "ann", b"first"],
        [2, "ann", b"the later one counts"],
        [130, "bob \u6d1e", b""],
        [70000, "ann", b"x" * 300],
    ]

    def shown(one):
        if isinstance(one, list):
            return [shown(item) for item in one]
        return {"$bytes": one.hex()} if isinstance(one, bytes) else one

    course = {
        "batches": shown(batches),
        "file": file_of(batches).hex(),
        "rows": [[no, name, row.hex()] for no, name, row in rows],
        "format": "8201",
    }
    text = json.dumps(course, ensure_ascii=False, indent=1)
    (FILES / "bytes.json").write_text(text + "\n", "utf-8", newline="\n")

    async def write():
        (FILES / "python.karyo").unlink(missing_ok=True)
        session = Session(FileStorage(FILES / "python.karyo"))
        plugin = session.writer("plugin")
        plugin.set("seen", {"of": "a plugin"})  # a number that is no row
        kernel = Kernel(session)
        assert await talk(kernel) == "ok"
        plugin.set("seen", {"of": "a plugin", "times": 2})
        await kernel.close()

    asyncio.run(write())


if __name__ == "__main__":
    record() if os.environ.get("KARYO_RECORD") else unittest.main()

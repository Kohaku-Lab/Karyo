"""The examples say what they are meant to say."""

import os
import subprocess
import sys
import unittest
from pathlib import Path

DOOR = Path(__file__).resolve().parent.parent

SAID = {
    "1_smallest": ["user      How is the fern?", "tool      dry", "assistant It is dry."],
    "2_tools": [
        "the turn ended: stopped",
        "[it goes on, and its end is told later]",
        "assistant Yes, I hear you. I am still looking.",
        "user      [look has ended] look is done",
        "tool      [stopped while it ran: it may have done some of its work]",
        "assistant Awake again.",
    ],
    "3_plugin": [
        "the turn ended: refused",
        "The user does not want that.",
        "'limit': 5",
    ],
    "4_again": [
        "[cut off: it may have done some of its work]",
        "assistant Shall I dig again?",
        "user      Water it instead.",
        "assistant It has water now.",
        "user      [Before: the user asked for the fern. It is green.]",
        "assistant Short and good.",
    ],
    "5_parts_alone": [
        "only the sensor: [300]",
        "a turn for ['hello', 'me too']",
        "runs then: ([2], [])",
        "(shortened)",
        "refused: the calls",
    ],
    "6_two_agents": [
        "0.01 dollars for ann/helper",
        "ann         tool      It is dry.",
        "[bob] Not today.",
        "Then I water it.",
    ],
    "7_all_your_own": [
        "[water {'litres': 90}]",
        "The fern had its litre.",
        "Evening: all is well.",
    ],
    "8_streaming": [
        "water begins",
        "user: Are you there?",
        "model: right",
        "model: Yes,",
        "turn over: ok",
        "model: The fern",
        "{'type': 'thinking'",
        "I water it",
        "ToolCall(id='a'",
        "right now.",
    ],
    "in_the_way_of_pi": [
        "look at the moss\nseen: the fern",
        "seen: the soil\ndig\ndug\nthe end: ok",
        "user      The moss before the fern!\n   assistant The moss first.",
        "user      And be quick.\n   assistant Then the fern.",
        "user      Also sum it up.\n   assistant In short: two dry plants.",
        "tool      Written down.",
    ],
    "in_the_way_of_claude_code": [
        "begins: read fern\nbegins: grep moss",
        "begins: edit fern\nends: edit fern\nbegins: read fern",
        "the turn: ok\nthe command: ok\nends: bash tests",
        "tool      read: done\n   user      Mind the roots.",
        "in the background as 5]\n   user      How far are you?",
        "user      /review\n   assistant Reviewed.",
    ],
    "in_the_way_of_agy": [
        "user      A small one!\n   assistant It is built, and small.",
        "user      Then plant flowers.\n   assistant Now the flowers.",
        "user      [subagent has ended] subagent: done",
    ],
}


class Examples(unittest.TestCase):
    def test_each_says_what_it_shows(self):
        for name, expected in SAID.items():
            with self.subTest(name):
                ran = subprocess.run(
                    [
                        sys.executable,
                        "-W",
                        "error",
                        str(DOOR / "examples" / f"{name}.py"),
                    ],
                    env={**os.environ, "PYTHONPATH": str(DOOR), "PYTHONUTF8": "1"},
                    check=False,
                    capture_output=True,
                    text=True,
                    encoding="utf-8",
                    timeout=60,
                )
                self.assertEqual((ran.returncode, ran.stderr), (0, ""))
                at = 0
                for line in expected:
                    found = ran.stdout.find(line, at)
                    self.assertGreaterEqual(found, 0, f"{line!r} is missing in\n{ran.stdout}")
                    at = found + len(line)


if __name__ == "__main__":
    unittest.main()

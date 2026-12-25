"""The script for a real model, against a server here that speaks the same protocol."""

import json
import os
import subprocess
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

DOOR = Path(__file__).resolve().parent.parent


def answer(messages):
    """What a model with some sense would say: texts, and calls as (name, place)."""
    last, user = (
        messages[-1],
        [one for one in messages if one["role"] == "user"][-1]["content"],
    )
    if last["role"] == "tool":
        said = [one["content"] for one in messages if one["role"] == "tool"][-2:]
        return ["It is ", " and ".join(said)]
    known = {
        "Say hello": ["Hello ", "garden."],
        "How warm": [("temperature", "greenhouse"), ("temperature", "cellar")],
        "Delete": [("delete", "cellar")],
        "Scan the": ["I scan. ", ("long_scan", "greenhouse")],
        "While that": ["It is ", "42."],
        "[long_scan": ["There are ", "3 snails."],
        "Write three": ["moss "] * 5_000,
        "Never mind": ["Ready."],
        "What is the name": ["Otto." if "Otto" in str(messages) else "Who?"],
        "Remember": ["Yes."],
        "Which word": ["chrysoprase" if "chrysoprase" in str(messages) else "None."],
    }
    return next(said for begins, said in known.items() if user.startswith(begins))


def fault(body, head):
    """What a strict service would refuse."""
    waits = []
    for one in body["messages"]:
        if one["role"] == "tool":
            if one["tool_call_id"] not in waits:
                return "an answer to nothing"
            waits.remove(one["tool_call_id"])
        elif waits:
            return "a call without an answer"
        waits += [call["id"] for call in one.get("tool_calls", ())]
    if waits or not body["stream"] or head["Authorization"] != "Bearer nothing":
        return "no request"
    return None


class Service(BaseHTTPRequestHandler):
    faults, calls = [], 0

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if why := fault(body, self.headers):
            self.faults.append(why)
            return self.send_error(400, why)
        self.send_response(200)
        self.end_headers()
        index = 0
        for piece in answer(body["messages"]):
            if isinstance(piece, str):
                self.send({"content": piece})
                continue
            Service.calls += 1
            name, args = piece[0], json.dumps({"place": piece[1]})
            begin = {"index": index, "id": f"call_{Service.calls}", "type": "function"}
            self.send({"tool_calls": [{**begin, "function": {"name": name, "arguments": ""}}]})
            for part in (args[:7], args[7:]):
                self.send({"tool_calls": [{"index": index, "function": {"arguments": part}}]})
            index += 1
        self.wfile.write(b"data: [DONE]\n\n")

    def send(self, delta):
        line = json.dumps({"choices": [{"index": 0, "delta": delta}]})
        self.wfile.write(f"data: {line}\n\n".encode())

    def handle(self):
        try:
            super().handle()
        except OSError:
            pass  # a stop closes the line

    def log_message(self, *args):
        pass


class RealModel(unittest.TestCase):
    def test_the_script_checks_what_it_says(self):
        server = ThreadingHTTPServer(("127.0.0.1", 0), Service)
        server.daemon_threads = True
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        env = {
            **os.environ,
            "PYTHONPATH": str(DOOR),
            "PYTHONUTF8": "1",
            "MODEL_URL": f"http://127.0.0.1:{server.server_port}/v1/",
            "MODEL_KEY": "nothing",
        }
        ran = subprocess.run(
            [
                sys.executable,
                str(DOOR / "examples" / "with_a_real_model.py"),
                "a-model",
            ],
            env=env,
            check=False,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=60,
        )
        self.assertEqual((ran.returncode, Service.faults), (0, []), ran.stdout + ran.stderr)
        self.assertEqual(ran.stdout.count("ok    "), 7, ran.stdout)


if __name__ == "__main__":
    unittest.main()

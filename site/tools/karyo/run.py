"""Runs every piece of Karyo's code on the site and keeps what it prints in src/data/ran.json.

    python tools/karyo/run.py [--check] [--here]

Needs `karyo` and `openai`, and for the other languages (doors.py) `cargo`, `npm`, Node and a C compiler: each
takes its released package. Each piece runs in a new folder, without a key, against answers written down before.
`--check` writes nothing and says what is different from the file. `--here` takes the packages that were built
in the checkout KARYO_LIBRARY names, before they are released; the `karyo` of this Python has to be that one.
"""

import ast
import asyncio
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
from contextlib import contextmanager
from datetime import date
from http.server import BaseHTTPRequestHandler, HTTPServer
from importlib.metadata import version
from pathlib import Path

import doors
from karyo.creature import AskModel, CallTool, Kernel, MayCall, ToolCall, TurnOver

SITE = Path(__file__).resolve().parents[2]
CODE = SITE / "src/snippets/karyo"
OUT = SITE / "src/data/ran.json"
KEPT = ("PATH", "SYSTEMROOT", "TEMP", "TMP", "PYTHONPATH", "COMSPEC", "PATHEXT", "WINDIR")
ENV = {key: os.environ[key] for key in KEPT if key in os.environ}
ENV |= {"PYTHONUTF8": "1", "PYTHONDONTWRITEBYTECODE": "1"}
SHOP = "Not yet: we have three. I can reserve those and order two more."


def run(folder, *command, env=ENV):
    done = subprocess.run([sys.executable, *map(str, command)], cwd=folder, env=env, capture_output=True, text=True, encoding="utf-8", timeout=60)
    if done.returncode or done.stderr:
        sys.exit(f"{command}\n{done.stdout}{done.stderr}")
    return done.stdout


class Service(BaseHTTPRequestHandler):
    """A service with the API of OpenAI: a call first, then the answer."""

    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        message = {"role": "assistant", "content": SHOP}
        if asked["messages"][-1]["role"] == "user":
            call = {"name": "check_stock", "arguments": '{"item": "fern"}'}
            message = {"role": "assistant", "content": None, "tool_calls": [{"id": "a", "type": "function", "function": call}]}
        answer = {"id": "x", "object": "chat.completion", "created": 0, "model": asked["model"], "choices": [{"index": 0, "finish_reason": "stop", "message": message}]}
        body = json.dumps(answer).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


@contextmanager
def service():
    """That service while it runs, as the variables that lead to it."""
    server = HTTPServer(("127.0.0.1", 0), Service)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        yield {"OPENAI_API_KEY": "none", "OPENAI_BASE_URL": f"http://127.0.0.1:{server.server_port}/v1"}
    finally:
        server.shutdown()


def size(folder):
    with service() as env:
        return run(folder, CODE / "size.py", env=ENV | env)


async def hero():
    """The first piece of the front page as it runs: which part of the picture, and what is said."""
    text = (CODE / "hero.py").read_text("utf-8")
    steps = []
    fern = ToolCall("a", "water", {"it": "fern"})
    answers = iter([["I water it right now.", fern], ["The fern has its water."]])

    async def model(messages):
        steps.append(["ask", len(messages)])
        for piece in next(answers):
            steps.append(["said", "water(fern)" if piece is fern else piece])
            yield piece

    async def water(it):
        # What was written before this began: the rows up to that of the call.
        steps.append(["rows", next(row["row"] for row in agents[0].session.rows() if row["type"] == "call")])
        steps.append(["call", f"water({it})"])
        steps.append(["result", f"The {it} has a litre."])
        return f"The {it} has a litre."

    agents = []

    class Watched(Kernel):
        def __init__(self, *args, **how):
            super().__init__(*args, **how)
            agents.append(self)

        def put(self, content, *args, **how):
            steps.append(["put", content])
            return super().put(content, *args, **how)

        async def __anext__(self):
            want = await super().__anext__()
            if isinstance(want, MayCall):
                steps.append(["may", f"{want.name}({want.args['it']})"])
                run_it = want.run

                def decided(*args, **how):
                    steps.append(["decide", "run"])
                    return run_it(*args, **how)

                want.run = decided
            elif isinstance(want, TurnOver):
                steps.append(["over", want.how])
            return want

    names = {"model": model, "tools": {"water": water}}
    exec("from karyo.creature import *", names)
    text = text.split("\n", 1)[1]
    code = compile("\n" + text, "hero.py", "exec", ast.PyCF_ALLOW_TOP_LEVEL_AWAIT)
    names["Kernel"] = Watched
    await eval(code, names)
    await agents[0].close()
    return steps


def shown_lines():
    text = (CODE / "cases.py").read_text("utf-8")
    return {name: code.strip() for code, name in re.findall(r"^(.*?)  #: (\w+)$", text, re.M)}


def everything():
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as home:
        home = Path(home)

        def folder(name):
            (home / name).mkdir()
            return home / name

        cases = {}
        for name in doors.CASES:
            cases[name] = {}
            for which in ("home", "karyo"):
                there = folder(f"{name}-{which}")
                if name == "power":
                    run(there, CODE / "cases.py", name, which, "begin")
                cases[name][which] = json.loads(run(there, CODE / "cases.py", name, which, *(["again"] if name == "power" else [])))
        parts = {file.stem: run(folder(f"part-{file.stem}"), file) for file in sorted((CODE / "parts").glob("*.py"))}
        docs = {file.name: run(folder(f"docs-{file.stem}"), file) for file in sorted((CODE / "docs").glob("*.py"))}
        os.chdir(folder("hero"))
        steps = asyncio.run(hero())
        os.chdir(SITE)
        smallest = "python/examples/1_smallest.py"
        python = {
            "version": version("karyo"),
            "hero": steps,
            "first": {"code": doors.smallest(smallest), "printed": run(folder("first"), doors.LIBRARY / smallest)},
            "size": size(folder("size")),
            "lines": shown_lines(),
            "parts": parts,
        }
        typescript = doors.typescript(home, service, cases)
        for way in (rust := doors.rust(home, service, cases), typescript):
            if any(way[key] != python[key] for key in ("size", "hero")) or way["first"]["printed"] != python["first"]["printed"]:
                sys.exit(f"another turn than in Python: {way}")
        return {
            "day": date.today().isoformat(),
            "cases": cases,
            "docs": docs,
            "python": python,
            "rust": rust,
            "typescript": typescript,
            "c": doors.c(home, rust["version"]),
        }


if __name__ == "__main__":
    now = everything()
    if "--check" in sys.argv:
        kept = json.loads(OUT.read_text("utf-8"))
        other = [key for key in now if key != "day" and now[key] != kept.get(key)]
        sys.exit(f"different now: {other}" if other else 0)
    OUT.write_text(json.dumps(now, ensure_ascii=False, indent=1) + "\n", "utf-8", newline="\n")
    count = len(now["docs"]) + 1
    count += sum(3 + len(now[door]["parts"]) + len(now[door].get("docs", ())) + 2 * len(now["cases"]) for door in ("python", "rust", "typescript"))
    print(count, "pieces ran")

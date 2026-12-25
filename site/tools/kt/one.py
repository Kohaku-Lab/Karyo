"""Runs one snippet of the KohakuTerrarium page with a scripted model and prints what it printed.

python one.py <snippet> <file for the result>, started by run.py in a folder and a home of its own.
"""

import ast
import asyncio
import contextlib
import io
import json
import sys
from pathlib import Path

import httpx

from kohakuterrarium import Agent
from kohakuterrarium.testing import subprocess_seam
from kohakuterrarium.testing.llm import ScriptedLLM

SNIPPETS = Path(__file__).parents[2] / "src/snippets/terrarium"


def call(name: str, /, **args: str) -> str:
    """A tool call as the model writes it."""
    lines = "\n".join(f"@@{key}={value}" for key, value in args.items())
    return f"[/{name}]\n{lines}\n[{name}/]"


# One list for each model a snippet uses, in the order they are first asked.
SAID = {
    "ask": [["Ferns and moss. Both burn in direct sun."]],
    "watch": [
        [
            call("read", path="notes.md"),
            "Keep the soil damp, and never put one in a south window.",
        ]
    ],
    "tool": [
        [
            call("check_stock", item="fern"),
            "Not yet: we have three. I can reserve those and order two more.",
        ]
    ],
    "plugin": [
        [
            call("write", path="orders.md", content="none"),
            "I may not touch the orders. Shall I ask Mei?",
        ]
    ],
    "two": [
        [
            call(
                "send_channel",
                channel="drafts",
                message="Fern. Likes shade. Water weekly.",
            ),
            "Sent.",
        ],
        ["Good. Add 'no direct sun' and print it."],
    ],
    "graph": [
        [
            call(
                "send_channel",
                channel="drafts",
                message="Fern. Likes shade. Water weekly.",
            ),
            "Sent.",
        ],
        [
            "Fern: likes shade, weekly water.",
            call(
                "group_add_node",
                config_path="creatures/clerk",
                name="helper",
                task="How much light does a fern need?",
            ),
            "A helper finds out.",
        ],
        ["Noted."],
    ],
    "chain": [
        ["This elegant fern would love a shady corner of your home."],
        ["Fern: shade, weekly water"],
    ],
    "later": [["Noted."], ["For Mei."]],
    "service": [["Ferns and moss."]],
}
# What the last model must have been shown: the work itself, not only an answer.
SHOWN = {
    "watch": "damp soil",
    "tool": "fern: 3",
    "plugin": "Orders are for people only.",
    "two": "Likes shade",
    "later": "reserved for Mei",
}


async def ask_service(app) -> str:
    async with app.router.lifespan_context(app):
        transport = httpx.ASGITransport(app)
        async with httpx.AsyncClient(
            transport=transport, base_url="http://shop"
        ) as web:
            answer = await web.post("/ask", params={"text": "Which plants like shade?"})
    assert list(Path("sessions").glob("*.kohakutr")), "the service saved no session"
    return answer.text


async def team_done(engine, asked) -> None:
    """The team of the graph: who heard whom, and who belongs to whom. A helper has the model of its creator."""
    for _ in range(200):
        seen = [json.dumps(model.call_log, default=str) for model in asked]
        printer = [one for one in seen if "A helper finds out." in one and "Likes shade" not in one]
        helper = [one for one in seen if "How much light does a fern need?" in one]
        if len(asked) == 3 and printer and helper:
            break
        await asyncio.sleep(0.1)
    else:
        told = [[one["content"] for one in model.call_log[-1] if one["role"] == "user"] for model in asked]
        raise AssertionError(f"{len(asked)} models were asked, the last time with {told}")
    creatures = {one.name: one for one in engine.list_creatures()}
    assert creatures["helper"].parent_creature_id == creatures["editor"].creature_id
    assert len({one.graph_id for one in creatures.values()}) == 1


async def run(name: str) -> str:
    asked: list[ScriptedLLM] = []
    said = iter(SAID[name])

    class Model(ScriptedLLM):
        """Takes its lines when it is first asked: a creature may build its model more than once."""

        async def chat(self, *args, **kwargs):
            if self not in asked:
                asked.append(self)
                self.__init__(next(said))
            async for chunk in super().chat(*args, **kwargs):
                yield chunk

    subprocess_seam.ScriptedLLM = Model
    text = (SNIPPETS / f"{name}.py").read_text(encoding="utf-8")
    if name == "graph":
        # The page ends at once; here the helper and the printer get to their turn before.
        text = text.replace("    await engine.remove", "    await team_done(engine)\n    await engine.remove")
    scope: dict = {"__name__": name, "team_done": lambda engine: team_done(engine, asked)}
    printed = io.StringIO()
    with contextlib.redirect_stdout(printed):
        code = compile(text, name, "exec", flags=ast.PyCF_ALLOW_TOP_LEVEL_AWAIT)
        waiting = eval(code, scope)
        if waiting is not None:
            await waiting
        if name == "service":
            print(await ask_service(scope["app"]))
    left = len(list(said))
    assert not left, f"{left} models were never asked"
    if name in SHOWN:
        seen = json.dumps(asked[-1].call_log[-1], default=str)
        assert SHOWN[name] in seen, f"the model was not shown {SHOWN[name]!r}"
    return printed.getvalue()


async def anatomy() -> str:
    """Every part that the page names is in the creature built from `creatures/whole`."""
    clerk = await Agent.build("creatures/whole", llm=ScriptedLLM(["Hello."]))
    await clerk.start()
    try:
        plugins = [p["name"] for p in clerk.plugins.list_plugins() if p["enabled"]]
        triggers = [entry.trigger_type for entry in clerk.trigger_manager.list()]
        parts = {
            "prompt": "small plant shop" in clerk.get_system_prompt(),
            "controller": clerk.config.reasoning_effort == "high",
            "tools": "check_stock" in clerk.registry.list_tools(),
            "triggers": triggers == ["TimerTrigger"],
            "subagents": "pricer" in clerk.registry.list_subagents(),
            "input": type(clerk.input).__name__ == "ShopChat",
            "output": type(clerk.output_router.default_output).__name__ == "ShopReply",
            "plugins": "permgate" in plugins,
            "memory": clerk.config.compact
            == {"threshold": 0.8, "keep_recent_turns": 5},
        }
    finally:
        await clerk.stop()
    missing = [name for name, there in parts.items() if not there]
    assert not missing, f"missing in the creature: {missing}"
    return ""


if __name__ == "__main__":
    wanted = sys.argv[1]
    result = asyncio.run(anatomy() if wanted == "anatomy" else run(wanted))
    Path(sys.argv[2]).write_text(result, encoding="utf-8")

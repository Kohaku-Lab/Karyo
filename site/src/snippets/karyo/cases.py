"""Five moments, each with the home-made loop and with Karyo: python cases.py CASE home|karyo [begin|again]

Prints what happened as JSON. A line that ends in `#: CASE` is shown on the page.
"""

import asyncio
import json
import os
import sys
import time
from pathlib import Path

from karyo.creature import AskModel, CallTool, Kernel, MayCall, Session, ToolCall, VaultStorage

exec(Path(__file__).with_name("homemade.py").read_text("utf-8"))

log = []


def told(who, text):
    log.append([who, text])


def as_dict(pieces):
    """An answer as the home-made loop keeps it."""
    calls = [{"id": p.id, "name": p.name, "args": p.args} for p in pieces if isinstance(p, ToolCall)]
    text = "".join(p for p in pieces if isinstance(p, str))
    return {"role": "assistant", "content": text, "calls": calls}


def home_model(*answers):
    left = iter(answers)

    async def model(messages):
        answer = as_dict(next(left))
        if answer["content"]:
            told("model", answer["content"])
        return answer

    return model


def karyo_model(*answers):
    left = iter(answers)

    async def model(messages):
        for piece in next(left):
            if isinstance(piece, str):
                told("model", piece)
            yield piece

    return model


async def bus(kernel, model, tools, may=lambda want: want.run()):
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():
                may(want)
            case CallTool(name, args):
                want.start(tools[name](**args))


def rows(messages):
    """A conversation as rows of who and what."""
    out = []
    for one in messages:
        role, content, calls = (one["role"], one["content"], one.get("calls", ())) if isinstance(one, dict) else (one.role, one.content, one.calls)
        names = [call["name"] if isinstance(call, dict) else call.name for call in calls]
        who = {"user": "you", "assistant": "model", "tool": "tool"}[role]
        out.append([who, " ".join(filter(None, [content, *(f"[wants {name}]" for name in names)]))])
    return out


FERN = ToolCall("a", "water", {"it": "fern"})
DIG = ToolCall("a", "dig", {})


async def say(which):
    async def water(it):
        told("tool", f"water({it}) begins")
        await asyncio.sleep(0.4)
        told("tool", f"water({it}) is done")
        return f"The {it} has a litre."

    told("you", "Water the fern.")
    if which == "home":
        messages = [{"role": "user", "content": "Water the fern."}]
        model = home_model([FERN], ["The fern has its water."], ["Yes, I am here."])
        way = asyncio.create_task(turn(messages, model, {"water": water}))
        await asyncio.sleep(0.15)
        told("you", "Are you there?")
        await way
        messages.append({"role": "user", "content": "Are you there?"})
        await turn(messages, model, {"water": water})
    else:
        kernel = Kernel()
        model = karyo_model([FERN], ["Yes, the water still runs."], ["The fern has its water."])
        asyncio.create_task(bus(kernel, model, {"water": water}))
        kernel.put("Water the fern.")
        await asyncio.sleep(0.15)
        told("you", "Are you there?")
        kernel.put("Are you there?")  #: say
        await kernel.all_done()
    return log


async def order(which):
    began, bars = time.perf_counter(), []

    def tool(name):
        async def work(it):
            start = time.perf_counter() - began
            await asyncio.sleep(0.2)
            bars.append([f"{name}({it})", round(start / 0.2), round((time.perf_counter() - began) / 0.2)])

        return work

    tools = {"look": tool("look"), "water": tool("water")}
    pieces = [ToolCall(str(at), name, {"it": it}) for at, (name, it) in enumerate([("look", "shelf"), ("look", "door"), ("water", "fern"), ("water", "moss")])]
    if which == "home":
        await turn([], home_model(pieces, ["Done."]), tools)
    else:
        kernel = Kernel()

        def may(want):
            want.run(ordered=want.name == "water")  #: order

        asyncio.create_task(bus(kernel, karyo_model(pieces, ["Done."]), tools, may))
        await kernel.put("Look around, then water both.")
    return sorted(bars, key=lambda bar: ["look(shelf)", "look(door)", "water(fern)", "water(moss)"].index(bar[0]))


async def stop(which):
    async def water(it):
        await asyncio.sleep(60)

    if which == "home":
        messages = [{"role": "user", "content": "Water the fern."}]
        way = asyncio.create_task(turn(messages, home_model([FERN]), {"water": water}))
        await asyncio.sleep(0.1)
        way.cancel()
        messages.append({"role": "user", "content": "Leave it, it rains."})
        return rows(messages)
    kernel = Kernel()
    asyncio.create_task(bus(kernel, karyo_model([FERN], ["Good."]), {"water": water}))
    kernel.put("Water the fern.")
    await asyncio.sleep(0.1)
    kernel.stop()  #: stop
    await kernel.put("Leave it, it rains.")
    return rows(kernel.line)[:-1]


async def back(which):
    first, dug, watered = "It is green.", "The hole is there.", "It has its water."
    if which == "home":
        messages = [{"role": "user", "content": "How is the fern?"}]
        model = home_model([first], [dug], [watered])
        await turn(messages, model, {})
        messages.append({"role": "user", "content": "Dig a hole."})
        await turn(messages, model, {})
        del messages[2:]
        messages.append({"role": "user", "content": "Water it."})
        await turn(messages, model, {})
        return {"now": rows(messages), "before": []}
    kernel = Kernel()
    asyncio.create_task(bus(kernel, karyo_model([first], [dug], [watered]), {}))
    await kernel.put("How is the fern?")
    await kernel.put("Dig a hole.")
    old = kernel.line
    await kernel.switch(kernel.line.grow(slice(0, 2)), "Water it.")  #: back
    return {"now": rows(kernel.line), "before": rows(old)[2:]}


async def power(which, when):
    async def dig():
        os._exit(0)  # the process is gone in the middle of the tool

    if which == "home":
        messages = []
        if when == "begin":
            messages.append({"role": "user", "content": "Dig a hole."})
            await turn(messages, home_model([DIG]), {"dig": dig})
        return rows(messages)
    kernel = Kernel(Session(VaultStorage("garden")))  #: power
    asyncio.create_task(bus(kernel, karyo_model([DIG] if when == "begin" else ["Shall I dig again?"]), {"dig": dig}))
    if when == "begin":
        await kernel.put("Dig a hole.")
    await kernel.all_done()
    return rows(kernel.line)


if __name__ == "__main__":
    print(json.dumps(asyncio.run(globals()[sys.argv[1]](*sys.argv[2:])), ensure_ascii=False))

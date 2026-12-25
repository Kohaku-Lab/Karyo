"""Closed in the middle and opened again; a branch from an earlier message; a summary."""

import asyncio
import tempfile
from pathlib import Path

from bus import bus
from karyo.creature import Kernel, Message, Session, ToolCall, VaultStorage
from models import scripted, show

digs = asyncio.Event()


async def dig(want):
    digs.set()
    await asyncio.Event().wait()


def opened(path, *answers):
    kernel = Kernel(Session(VaultStorage(path)), "gardener")
    return kernel, asyncio.create_task(bus(kernel, scripted(*answers), dig))


async def main():
    path = Path(tempfile.mkdtemp()) / "garden"

    kernel, _ = opened(path, ["The fern is green."], [ToolCall("a", "dig", {})])
    await kernel.put("How is the fern?")
    kernel.put("Dig a hole.")
    await digs.wait()
    kernel.kill()  # the program is killed

    kernel, _ = opened(path, ["Shall I dig again?"], ["It has water now."], ["Short and good."])
    await kernel.all_done()  # it goes on by itself, for the turn had not ended
    show("opened again", kernel.line)

    await kernel.switch(kernel.line.grow(slice(0, 2)), "Water it instead.")
    show("a branch behind the first answer", kernel.line)

    summary = Message("user", "[Before: the user asked for the fern. It is green.]")
    kernel.switch(kernel.line.grow(summary, slice(2, None)))
    await kernel.put("Go on.")
    show("with a summary", kernel.line)
    await kernel.close()


asyncio.run(main())

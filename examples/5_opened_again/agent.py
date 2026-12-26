"""The program is killed while a tool runs, and opened again."""

import asyncio
import tempfile
from pathlib import Path

from karyo.creature import AskModel, CallTool, FileStorage, Kernel, MayCall, Session, ToolCall

digs = asyncio.Event()


async def model(messages):
    if messages[-1].role == "user":
        yield ToolCall("a", "dig", {})
    else:
        yield "Shall I dig again?"


async def dig():
    digs.set()
    await asyncio.sleep(3600)


async def run(kernel):
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():
                want.run()
            case CallTool():
                want.start(dig())


async def main():
    file = Path(tempfile.mkdtemp()) / "garden"

    # With retry it asks again after a dropped connection.
    kernel = Kernel(Session(FileStorage(file)), retry=True)
    loop = asyncio.create_task(run(kernel))
    kernel.put("Dig a hole.")
    await digs.wait()
    kernel.kill()  # as the end of the program would
    await loop

    kernel = Kernel(Session(FileStorage(file)), retry=True)
    loop = asyncio.create_task(run(kernel))
    await kernel.all_done()  # it goes on by itself, for the turn had not ended
    for one in kernel.line:
        print(f"{one.role}: {one.content or one.calls[0].name}")
    await kernel.close()
    await loop


asyncio.run(main())

"""The smallest agent: a model, one message, an answer."""

import asyncio

from karyo.creature import AskModel, Kernel, TurnOver
from models import scripted

model = scripted(["Hello! ", "What shall we grow?"])


async def main():
    kernel = Kernel()
    kernel.add("system", "You keep a garden.")
    kernel.put("Hi.")

    async for want in kernel:
        match want:
            case AskModel(messages):
                async for piece in model(messages):
                    want.answer(piece)
                want.end()
            case TurnOver():
                break

    print(kernel.line[-1].content)


asyncio.run(main())

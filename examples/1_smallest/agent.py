"""The smallest agent: a model, one message, an answer."""

import asyncio

from karyo.creature import AskModel, Kernel, TurnOver


async def model(messages):
    yield "Hello! "
    yield "What shall we grow?"


async def main():
    kernel = Kernel()
    kernel.put("Hi.")
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case TurnOver():
                break
    print(kernel.line[-1].content)


asyncio.run(main())

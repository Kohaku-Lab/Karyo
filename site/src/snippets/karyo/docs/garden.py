"""The loop of the docs, and a model whose answers are written down before."""

import asyncio

from karyo.creature import AskModel, CallTool, MayCall, ToolCall


#: show
async def carry(kernel, model, tools, may=lambda want: want.run()):
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():
                may(want)
            case CallTool(name, args):
                want.start(tools[name](**args))


#: end


def scripted(*answers):
    left = iter(answers)

    async def model(messages):
        for piece in next(left):
            yield piece

    return model


def call(name, **args):
    call.number += 1
    return ToolCall(str(call.number), name, args)


call.number = 0


async def slowly(answer, seconds=0.3):
    await asyncio.sleep(seconds)
    return answer

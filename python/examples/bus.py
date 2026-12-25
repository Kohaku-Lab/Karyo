"""The way between a kernel and a model with tools, for the examples that need no other."""

from karyo.creature import AskModel, CallTool, MayCall


async def bus(kernel, model, tool=None, may=lambda want: want.run()):
    """``tool(want)`` returns the result of a call; ``may(want)`` says how one runs."""
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():
                may(want)
            case CallTool():
                want.start(tool(want))

"""The smallest whole agent: a model, one tool, one message."""

import asyncio

from karyo.creature import (
    AskModel,
    CallTool,
    Kernel,
    MayCall,
    ToolCall,
    TurnOver,
)


async def model(messages):
    """Your model service goes here. This one calls the tool, then answers."""
    if messages[-1].role == "user":
        yield ToolCall("a", "look", {"at": "fern"})
    else:
        yield "It is dry."


async def look(at):
    return "dry"


async def main():
    kernel = Kernel()
    kernel.put("How is the fern?")
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():  # may this call run? yes
                want.run()
            case CallTool("look", args):
                want.start(look(**args))
            case TurnOver():
                break
    for message in kernel.line:  # the conversation
        print(f"{message.role:10}{message.content or '(tool call: look)'}")


asyncio.run(main())

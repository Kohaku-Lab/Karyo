"""Plugins are plain Python on the way between a want and its answer. The kernel knows of none."""

import asyncio

from karyo.creature import (
    AskModel,
    CallTool,
    Kernel,
    MayCall,
    Message,
    ToolCall,
    TurnOver,
)
from models import scripted, show

model = scripted(
    [
        ToolCall("a", "delete", {"all": True}),
        ToolCall("b", "search_old", {"for": "moss"}),
    ],
    [ToolCall("c", "search", {"for": "fern"})],
    ["never reached"],
)


async def ask_the_user(want):
    await asyncio.sleep(0)  # until they have answered
    want.refuse("The user does not want that.")


async def tool(want):
    return f"{want.name}({want.args}) ran, and said a great deal"[:40]  # 5. what the model reads


async def main():
    kernel, requests_left = Kernel(), 2
    kernel.put("Tidy up.")

    async for want in kernel:
        match want:
            case AskModel() if requests_left == 0:  # 1. whether the model is asked
                want.refuse()
            case AskModel(messages):
                requests_left -= 1
                messages.append(Message("user", "It is Saturday."))  # 2. what is sent
                want.start(want.answer_all(model(messages)))  # 3. what it said passes here
            case MayCall("delete"):  # 4. whether a call runs, and as what
                want.start(ask_the_user(want))
            case MayCall("search_old", args):
                want.run("search", {**args, "limit": 5})
            case MayCall():
                want.run()
            case CallTool():
                want.start(tool(want))
            case TurnOver(how):
                print("the turn ended:", how)
                break

    show("the conversation", kernel.line)


asyncio.run(main())

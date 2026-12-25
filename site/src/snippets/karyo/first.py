import asyncio

from karyo.creature import AskModel, CallTool, Kernel, MayCall, ToolCall, TurnOver

answers = iter([
    ["Let me look. ", ToolCall("a", "look", {"at": "fern"})],
    ["The fern is dry."],
])

async def model(messages):  # put your model here
    for piece in next(answers):
        yield piece

async def look(at):
    return f"The earth of the {at} is dry."

async def main():
    kernel = Kernel()
    kernel.put("How is the fern?")
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():
                want.run()
            case CallTool("look", args):
                want.start(look(**args))
            case TurnOver():
                break
    for message in kernel.line:
        print(message.role, message.content)

asyncio.run(main())

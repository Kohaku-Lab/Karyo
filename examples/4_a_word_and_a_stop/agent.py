"""Somebody speaks while a tool runs, and somebody stops the next one."""

import asyncio

from karyo.creature import AskModel, CallTool, Kernel, MayCall, ToolCall

digs, may_end, searches = asyncio.Event(), asyncio.Event(), asyncio.Event()


async def model(messages):
    last = messages[-1]
    if last.call_id:  # nobody has said this: a call has ended in the background
        yield "The pond is there."
        return
    match last.content:
        case "Dig a pond.":
            yield ToolCall("a", "dig", {})
        case "Are you there?":
            yield "Yes. I am still digging."
        case "Look through every file.":
            yield ToolCall("b", "search", {})


async def dig():
    digs.set()
    await may_end.wait()
    return "A pond, two metres deep."


async def search():
    searches.set()
    await asyncio.sleep(3600)  # a stop cancels it


async def run(kernel):
    tools = {"dig": dig, "search": search}
    async for want in kernel:
        match want:
            case AskModel(messages):
                want.start(want.answer_all(model(messages)))
            case MayCall():
                want.run()
            case CallTool(name, args):
                want.start(tools[name](**args))


async def main():
    kernel = Kernel()
    loop = asyncio.create_task(run(kernel))

    kernel.put("Dig a pond.")
    await digs.wait()
    await kernel.put("Are you there?")  # answered while the tool digs
    print(kernel.last_answer)
    may_end.set()
    await kernel.all_done()
    print(kernel.last_answer)

    turn = kernel.put("Look through every file.")
    await searches.wait()
    kernel.stop()  # the turn; stop_all() ends what runs in the background too
    print("the turn:", await turn)
    await kernel.all_done()
    print(kernel.line[-1].content)  # no call is left without an answer
    await kernel.close()
    await loop


asyncio.run(main())

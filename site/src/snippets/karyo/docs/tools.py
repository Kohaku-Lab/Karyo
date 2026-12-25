import asyncio

from garden import call, carry, scripted
from karyo.creature import Kernel, MayCall

model = scripted([call("water", it="fern"), call("water", it="moss"), call("search", words="shade"), call("delete")], ["Done."])
running = []


async def water(it):
    running.append(it)
    beside = running != [it]
    await asyncio.sleep(0.05)
    running.remove(it)
    return f"The {it} has its water, {'beside another' if beside else 'one after the other'}."


async def search(words, limit):
    return f"{limit} pages about {words}"


async def main():
    #: show
    def may(want):
        match want:
            case MayCall("delete"):
                want.refuse("The user does not want that.")
            case MayCall("search", args):
                want.run(args={**args, "limit": 5})
            case MayCall(name):
                want.run(ordered=name == "water")

    #: end
    kernel = Kernel()
    loop = asyncio.create_task(carry(kernel, model, {"water": water, "search": search}, may))
    await kernel.put("Look after the plants.")
    for message in kernel.line:
        if message.role == "tool":
            print(message.content)
    loop.cancel()


asyncio.run(main())

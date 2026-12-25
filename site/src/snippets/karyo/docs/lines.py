import asyncio

from garden import carry, scripted
from karyo.creature import Kernel, Message

model = scripted(["It is green."], ["The hole is there."], ["It has its water."])


async def main():
    kernel = Kernel()
    loop = asyncio.create_task(carry(kernel, model, {}))
    await kernel.put("How is the fern?")
    await kernel.put("Dig a hole.")
    #: show
    # A branch behind the second message.
    old = kernel.line
    await kernel.switch(old.grow(slice(0, 2)), "Water it.")

    # A summary in the place of the first two.
    summary = Message("user", "[Before: the fern is green.]")
    kernel.switch(kernel.line.grow(summary, slice(2, None)))

    print([message.content for message in kernel.line])
    print([message.content for message in old])
    #: end
    loop.cancel()


asyncio.run(main())

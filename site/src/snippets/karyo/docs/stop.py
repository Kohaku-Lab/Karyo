import asyncio

from garden import call, carry, scripted, slowly
from karyo.creature import Kernel

model = scripted([call("look")], ["Gladly."])
tools = {"look": lambda: slowly("All of it.", 60)}


async def main():
    kernel = Kernel()
    loop = asyncio.create_task(carry(kernel, model, tools))
    #: show
    turn = kernel.put("Look through every file.")
    await asyncio.sleep(0.1)
    kernel.stop()
    print(await turn)

    await kernel.put("Only the first one, then.")
    for message in kernel.line:
        print(f"{message.role}: {message.content or message.calls[0].name}")
    #: end
    loop.cancel()


asyncio.run(main())

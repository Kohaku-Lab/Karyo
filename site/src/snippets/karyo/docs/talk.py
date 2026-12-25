import asyncio

from garden import call, carry, scripted, slowly
from karyo.creature import Kernel

model = scripted([call("water")], ["Yes, the water still runs."], ["The fern has its water."], ["Good morning."])
tools = {"water": lambda: slowly("The fern has a litre.")}


async def main():
    #: show
    kernel = Kernel()
    loop = asyncio.create_task(carry(kernel, model, tools))

    kernel.put("Water the fern.")
    await asyncio.sleep(0.1)  # the tool runs
    print(await kernel.put("Are you there?"))
    await kernel.all_done()
    await kernel.put("It is nine.", sender="timer", own_turn=True)

    for message in kernel.line:
        print(f"{message.role}: {message.content or message.calls[0].name}")
    #: end
    loop.cancel()


asyncio.run(main())

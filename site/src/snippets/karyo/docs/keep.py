import asyncio

from garden import call, carry, scripted, slowly
from karyo.creature import FileStorage, Kernel, Session

model = scripted([call("dig")], ["Shall I dig again?"])
tools = {"dig": lambda: slowly("A hole.", 60)}


async def main():
    #: show
    kernel = Kernel(Session(FileStorage("garden")))
    loop = asyncio.create_task(carry(kernel, model, tools))
    kernel.put("Dig a hole.")
    await asyncio.sleep(0.3)
    kernel.kill()  # as if the program were gone

    # The next start of the program.
    kernel = Kernel(Session(FileStorage("garden")))
    loop = asyncio.create_task(carry(kernel, model, tools))
    await kernel.all_done()
    for message in kernel.line:
        print(f"{message.role}: {message.content or message.calls[0].name}")
    #: end
    await kernel.close()
    loop.cancel()


asyncio.run(main())

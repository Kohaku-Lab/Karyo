import asyncio

from garden import scripted
from karyo.creature import AskModel, ChooseEvents, Kernel

model = scripted(["Hello Ann."], ["Hello Bob."], ["Hello Cho."])


async def main():
    #: show
    kernel = Kernel(choose=True)
    for name in ("Ann", "Bob", "Cho"):
        kernel.put(f"This is {name}.")

    async for want in kernel:
        match want:
            case ChooseEvents(at, events):  # one message for each turn
                want.take(events[0])
            case AskModel(messages):
                print(messages[-1].content)
                want.start(want.answer_all(model(messages)))
                #: end
                if len(messages) == 5:
                    break


asyncio.run(main())

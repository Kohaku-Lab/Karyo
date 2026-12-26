import asyncio

from garden import call, scripted
from karyo.creature import AskModel, CallTool, Kernel, MayCall, Message, TurnOver

model = scripted([call("bash", line="rm -r fern"), call("search", words="shade")], ["never reached"])
tools = {}
money = 1


def tool(work):
    tools[work.__name__] = work


@tool
async def search(words, limit):
    return f"{limit} pages about {words}"


async def ask_the_user(want):
    await asyncio.sleep(0)  # until they have answered
    want.refuse("The user does not want that.")


def today():
    return "It is Sunday."


async def main():
    global money
    kernel = Kernel()
    kernel.put("Look after the fern.")
    async for want in kernel:
        #: show
        match want:
            case AskModel() if money <= 0:
                want.refuse()  # the turn ends here
            case AskModel(messages):
                # Changes what is sent, not what is kept.
                messages.append(Message("user", today()))
                want.start(want.answer_all(model(messages)))
                #: skip
                money -= 1
                #: end
            case MayCall("bash"):
                # Only this call waits, not the program.
                want.start(ask_the_user(want))
            case MayCall("search", args):
                # It runs, but as you want it.
                want.run(args={**args, "limit": 5})
            #: end
            case CallTool(name, args):
                want.start(tools[name](**args))
            case TurnOver():
                break
    for message in kernel.line[2:]:
        print(message.content)


asyncio.run(main())

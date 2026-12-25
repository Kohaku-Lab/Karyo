import asyncio

from garden import call, carry, scripted
from karyo.creature import Kernel, Session

model = scripted([call("ask_helper", question="How much light does a fern need?")], ["Put it into the shade."])
helper_model = scripted(["Little: it likes the shade."])
session = Session()


#: show
async def ask_helper(question):
    helper = Kernel(session, "agent/helper")
    loop = asyncio.create_task(carry(helper, helper_model, {}))
    await helper.put(question)
    answer = helper.line[-1].content
    await helper.close()
    return answer


#: end


async def main():
    kernel = Kernel(session, "agent")
    loop = asyncio.create_task(carry(kernel, model, {"ask_helper": ask_helper}))
    await kernel.put("Where does the fern go?")
    print(kernel.line[-1].content)
    print(session.names())
    loop.cancel()


asyncio.run(main())

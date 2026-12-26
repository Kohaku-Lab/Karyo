from karyo.creature import AskModel, CallTool, Kernel, MayCall, Session, TurnOver, VaultStorage

#: show
kernel = Kernel(Session(VaultStorage("garden")))  #= rows
kernel.put("Water the fern.")  #= put

async for want in kernel:
    match want:
        case AskModel(messages):  #= ask
            want.start(want.answer_all(model(messages)))  #= said
        case MayCall("delete"):
            want.refuse("The user does not want that.")
        case MayCall():  #= may
            want.run()  #= decide
        case CallTool(name, args):  #= call
            want.start(tools[name](**args))  #= result
        case TurnOver():  #= over
            break
#: end

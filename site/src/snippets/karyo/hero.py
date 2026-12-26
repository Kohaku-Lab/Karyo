from karyo.creature import AskModel, CallTool, FileStorage, Kernel, MayCall, Session, TurnOver

#: show
kernel = Kernel(Session(FileStorage("garden")))  #= rows
kernel.put("Water the fern.")  #= put

async for want in kernel:
    match want:
        case AskModel(messages):  #= ask
            want.start(want.answer_all(model(messages)))  #= said
        case MayCall("delete"):
            want.refuse("The user does not want that.")
        case MayCall():  #= may
            want.run()  #= decide
        case CallTool():  #= call
            want.start(tools)  #= result
        case TurnOver():  #= over
            break
#: end

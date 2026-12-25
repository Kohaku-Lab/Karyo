from karyo.creature import AskModel, CallTool, Kernel, MayCall, Session, TurnOver, VaultStorage

kernel = Kernel(Session(VaultStorage("garden")))
kernel.put("Water the fern.")

async for want in kernel:
    match want:
        case AskModel(messages):
            want.start(want.answer_all(model(messages)))
        case MayCall("delete"):
            want.refuse("The user does not want that.")
        case MayCall():
            want.run()
        case CallTool(name, args):
            want.start(tools[name](**args))
        case TurnOver():
            break

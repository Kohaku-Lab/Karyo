from karyo.creature import core

loop = core.Core()
wants = loop.start() + loop.step(core.Event("How is the fern?"))
while wants:
    match wants.pop(0):
        case core.AskModel(request=number):
            wants += loop.step(core.ModelSaid(number, "It is dry."))
            wants += loop.step(core.ModelDone(number))
        case core.TurnOver(how=how):
            print(how, [message.content for message in loop.line])

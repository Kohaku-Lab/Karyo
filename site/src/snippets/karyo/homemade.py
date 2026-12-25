async def turn(messages, model, tools):
    while True:
        answer = await model(messages)
        messages.append(answer)
        if not answer["calls"]:
            return
        for call in answer["calls"]:
            result = await tools[call["name"]](**call["args"])
            messages.append({"role": "tool", "id": call["id"], "content": result})

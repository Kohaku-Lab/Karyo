from karyo.creature import Queue

queue = Queue()
queue.put("Hello.", sender="ann")
queue.put("The timer rang.", sender="timer", own_turn=True)
queue.put("Me too.", sender="bob")

while events := queue.claim():
    print([event.content for event in events])

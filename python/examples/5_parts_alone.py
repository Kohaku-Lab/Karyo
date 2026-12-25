"""The session, the queue, the calls and the conversation, each alone."""

from karyo.creature import Calls, Line, MemoryStorage, Message, Queue, Session, ToolCall

# A notebook that several write into: one order for all, a name for each.
storage = MemoryStorage()
session = Session(storage)
alice, sensor = session.writer("alice"), session.writer("sensor")
alice.write("note", text="moved the fern")
sensor.write("light", lux=300)
alice.write("note", text="watered it")
session.commit()

again = Session(storage)
for row in again.rows():
    print(row)
print("only the sensor:", [row["lux"] for row in again.rows("sensor")])

# Who is next? People share a turn, a timer wants one of its own.
queue = Queue()
queue.put("hello", sender="ann")
queue.put("the timer rang", sender="timer", own_turn=True)
queue.put("me too", sender="bob")
queue.put("and again", sender="timer")
while events := queue.claim():
    print("a turn for", [event.content for event in events])

# Ordered calls run one after the other, the others at once.
calls = Calls()
first, second = calls.add(ordered=True), calls.add(ordered=True)
print("runs:", calls.start_ready())
calls.end(first)
print("runs then:", calls.start_ready())

# A conversation in which every call has its answer directly behind it. It never changes: what
# is different is a new line, and the messages of the old one are shared.
line = Line()
line.add("user", "Read the contract.")
line.add("assistant", "I read it.", calls=[ToolCall("a", "read", {})])
line.add("tool", "three thousand lines", tool_call_id="a")
line.add("assistant", "Paragraph 3 is wrong.")
shorter = line.grow(slice(0, 2), Message("tool", "(shortened)", tool_call_id="a"), slice(3, None))
print("shortened:", [message.content for message in shorter])
try:
    line.grow(slice(0, 2), Message("user", "Never mind."))
except ValueError as fault:
    print("refused:", fault)

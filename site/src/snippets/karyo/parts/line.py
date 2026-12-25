from karyo.creature import Line, Message, ToolCall

line = Line()
line.add("user", "Read the contract.")
line.add("assistant", calls=[ToolCall("a", "read", {})])
line.add("tool", "three thousand lines", tool_call_id="a")

short = Message("tool", "(shortened)", tool_call_id="a")
other = line.grow(slice(0, 2), short)
print(line[-1].content, "|", other[-1].content)

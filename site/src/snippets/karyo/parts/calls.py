from karyo.creature import Calls

calls = Calls()
look = calls.add()
fern = calls.add(ordered=True)
moss = calls.add(ordered=True)

print("begin:", calls.start_ready()[0])
calls.end(fern)
print("then: ", calls.start_ready()[0])

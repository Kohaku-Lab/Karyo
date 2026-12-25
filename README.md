# Karyo

Karyo is the kernel of an agent: its loop, without the model, the tools and the screen. The word is from *karyon*, Greek for nut
and kernel; *karyo-* names the nucleus of a cell.

You tell an agent something while its tool still runs. Does it hear you now or later? What becomes of the tool, and where does
its result go? And if the program is killed in that moment, what does the agent know afterwards? Karyo answers these
questions once, so that an agent program does not have to.

```python
kernel = Kernel(Session(VaultStorage("garden")))
kernel.put("Look after the fern.")

async for want in kernel:
    match want:
        case AskModel(messages):                  # ask the model, piece by piece
            want.start(want.answer_all(model(messages)))
        case MayCall("delete"):                   # may this run, and how?
            want.refuse("The user does not want that.")
        case MayCall():
            want.run()
        case CallTool(name, args):                # run it
            want.start(tools[name](**args))
        case TurnOver():
            break
```

- A second message is heard at the next boundary. Calls that run go on beside the turn, and their results come later.
- Calls of one answer run side by side, or in order where you say so. Each gets one answer, at its place.
- `kernel.stop()` ends everything. `kernel.switch(line, "something else")` goes back to any message.
- With a session, everything is on disk before a tool begins. Opened again, the agent goes on, and nothing runs twice.

**How to think of it.** The kernel is the CPU and has the whole program. What comes in are interrupts, and `queue` holds them.
The model, the tools, the user, the timer and the disk are devices. The `async for` is the bus: it carries wants to a device and
what came of them back, and decides nothing. A plugin is plain Python on the bus.

## The parts

| Part | What it is | Uses |
|---|---|---|
| `queue` | events that wait, and which of them a turn may take | `vocab` |
| `calls` | which call runs when, who waits for whom, one result for each | `vocab` |
| `conversation` | messages that never change, and lines of them | `vocab` |
| `storage` | where the bytes of a session are: in memory, in a KohakuVault, in your own | nothing |
| `session` | rows of many writers in one order, and where each of them goes on | `storage`, `protocol`, `conversation` |
| `protocol` | what goes into the core, what comes out, what is written down | `conversation` |
| `core` | the course of a turn | `queue`, `calls`, `conversation`, `protocol` |

Each can be used alone, from Rust and from Python (`python/examples/5_parts_alone.py`). `core.Core` is the kernel without asyncio;
[docs/host.md](docs/host.md) has all its
words, and says what whoever drives it has to do.

From C, and from TypeScript over WebAssembly, the same core takes and gives MessagePack: [docs/format.md](docs/format.md).

## More

`python/examples/` has eight small programs that run without a key, and three that work in the way of pi, Claude Code and agy.
[docs/choices.md](docs/choices.md) says what Karyo decides by itself and how to choose otherwise. [docs/building.md](docs/building.md) says how to build and test.
A program that has another SQLite in the same process must not open the file of a `VaultStorage` with it too.

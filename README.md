<h1 align="center"><img src="pictures/mark.svg" width="44" align="center" alt=""> Karyo</h1>

<p align="center"><b>The bare metal for building agents.</b><br>A solid base for any kind of them. How yours works is up to you.</p>

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="pictures/board-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="pictures/board-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="pictures/board-dark.svg">
  <img src="pictures/board-light.svg" width="100%" alt="Karyo is an amber stone in a purple jar. You, a timer and another agent put something in. It asks the model, your rules and your tools, and gets words, a decision and results back. Every step goes to the disk.">
</picture>
</p>

<p align="center">
  <a href="https://pypi.org/project/karyo/"><img src="https://img.shields.io/pypi/v/karyo?color=5a4fcf&amp;labelColor=4a4038" alt="Latest version on PyPI"></a>
  <a href="https://pypi.org/project/karyo/"><img src="https://img.shields.io/badge/python-3.10%2B-0f52ba?labelColor=4a4038" alt="Python 3.10 or newer"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/rust-no%20dependencies-966200?labelColor=4a4038" alt="As a Rust library it has no dependencies"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-1b6b5a?labelColor=4a4038" alt="License: Apache 2.0"></a>
</p>

<p align="center">English · <a href="README.zh-TW.md">繁體中文</a></p>

You have written this loop: ask the model, run what it calls, ask again. Then somebody speaks while a tool runs, a call has to be refused, the program is killed halfway, and the loop grows until nobody wants to touch it. Karyo is that loop with all of this in it and nothing else, written in Rust and used from Python, TypeScript or Rust. It prescribes no kind of agent. It tells you what it wants, and you do it.

```bash
pip install karyo                # Python
cargo add karyo                  # Rust
```

For TypeScript and JavaScript `@kohaku-lab/karyo` comes to npm in the next days; its file is in the [release](https://github.com/Kohaku-Lab/Karyo/releases) already.

```python
from karyo.creature import AskModel, CallTool, Kernel, MayCall, TurnOver

async def agent(model, tools, said):
    kernel = Kernel()
    kernel.put(said)
    async for want in kernel:
        match want:
            case AskModel(messages):          # ask the model, word by word
                want.start(want.answer_all(model(messages)))
            case MayCall("delete"):           # may this call run?
                want.refuse("The user does not want that.")
            case MayCall():
                want.run()
            case CallTool(name, args):        # run it
                want.start(tools[name](**args))
            case TurnOver():                  # nothing is left to do
                return kernel.line[-1].content
```

That is a whole agent. `model(messages)` is an async generator of yours that yields text and `ToolCall`s as the service sends them, `tools` is a dict of async functions. The `async for` only carries: it takes a want to a device and brings back what came of it. Karyo keeps the order of things; how your agent behaves is written here, by you.

## What a loop of your own forgets

This is what Karyo does unless you choose otherwise.

### Somebody speaks while a tool runs

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="pictures/turn-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="pictures/turn-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="pictures/turn-dark.svg">
  <img src="pictures/turn-light.svg" width="100%" alt="A turn as time goes on. You: Water the fern. The model begins to answer and calls the tool in mid-sentence. While the tool runs you ask: Are you there? The model answers at once. The tool ends, and the model tells its result.">
</picture>
</p>

A call begins as soon as the model has written it, while the sentence round it goes on. A second message does not wait for the tool: the call moves beside the talk, the model answers, and the result is told when it is there. While the model itself is speaking, a message waits until it has finished.

```python
kernel.put("Water the fern.")
kernel.put("Are you there?")     # at any time, also from a timer or another agent
await kernel.all_done()
```

### Four calls at once, two of them in order

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="pictures/order-dark.svg">
  <img src="pictures/order-light.svg" width="460" alt="look(shelf) and look(door) run at the same time as water(fern). water(moss) waits for water(fern). The model is asked again once all four have ended.">
</picture>
</p>

Calls of one answer run side by side, or one after the other where you say so. Each gets exactly one answer, and the model reads them in the order in which it asked.

```python
case MayCall(name):
    want.run(ordered=name == "water", background=name == "grow")
```

### Stop

```python
turn = kernel.put("Look through every file.")
kernel.stop()                    # from anywhere, while it works
print(await turn)                # stopped
```

A tool that is told to stop has five seconds to end. After that the conversation goes on without it, and no call is left without an answer, which a model service would refuse.

### Back to an earlier message

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="pictures/lines-dark.svg">
  <img src="pictures/lines-light.svg" width="460" alt="A conversation of three messages. From the second one a new line goes on with: Water it. The old line is still there.">
</picture>
</p>

A conversation never changes. What is different is a new line, and both share the messages they have in common. To edit, to branch and to put a summary in the place of what was said are the same operation:

```python
# A branch behind the second message.
await kernel.switch(kernel.line.grow(slice(0, 2)), "Water it.")

# A summary in the place of the first two.
summary = Message("user", "[Before: the fern is green.]")
kernel.switch(kernel.line.grow(summary, slice(2, None)))
```

### Killed in the middle

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="pictures/power-dark.svg">
  <img src="pictures/power-light.svg" width="460" alt="The program is killed while the tool dig runs. Every step until then is in the file. Opened again, the loop goes on, and the model asks: Shall I dig again?">
</picture>
</p>

```python
kernel = Kernel(Session(VaultStorage("garden")))
```

With a session, a call is in the file before its tool begins. When the program is killed and you open the same file again, the agent goes on where it stood. No call runs a second time: the model is told which ones were cut off. If the computer itself loses power, the last moments can be missing; the file stays whole.

## Yours to decide

Karyo has no idea of its own of what an agent should be. When a message is heard, which calls run together, what a stop does and what the model is told are written by you. Where you write nothing, it does what this page describes.

| | You write | Default |
|---|---|---|
| When is a message read? | `Kernel(choose=True)`, and `ChooseEvents` asks you | At once; calls that run move aside |
| Which calls run side by side? | `ordered=True` or `after=[ids]` in `want.run()` | All of them |
| When does a turn end? | `want.skip()` ends it sooner | After an answer without calls |
| How long may a stopped tool take? | `patience=1` in `want.start()` | Five seconds |
| What is the model told? | anything, in `messages` | All that was said |

[Every decision, its default and how to have it otherwise](docs/choices.md) is one page. Little is fixed, and the page says why. The model is never asked while a call has no answer, for example, because its service refuses such a conversation.

### In the way of agents you know

Three programs follow the order in which known agents handle messages, calls and stops. For the first two, that order was compared with pi-agent-core 1.12.0 and Claude Code 2.1.358 themselves, in the situations named at the top of each program. The third follows agy's documentation and was not compared. Each says what differs.

- [pi](python/examples/in_the_way_of_pi.py): one message steers now, another waits until the work is done
- [Claude Code](python/examples/in_the_way_of_claude_code.py): what only reads runs together, what changes something runs alone
- [agy](python/examples/in_the_way_of_agy.py): one setting says whether a message waits for the end of the turn

## Rules and plugins

Karyo knows no plugins. Whatever wants a say is plain Python between a want and its answer:

```python
case AskModel() if money <= 0:
    want.refuse()                                    # the turn ends here
case AskModel(messages):
    messages.append(Message("user", today()))        # changes what is sent, not what is kept
    want.start(want.answer_all(model(messages)))
case MayCall("bash", args):
    want.start(ask_the_user(want))                   # only this call waits, not the program
case MayCall("search", args):
    want.run(args={**args, "limit": 5})              # runs, but as you want it
```

A sub-agent is a second `Kernel` in the same session, under a name of its own. So is an agent inside a plugin.

## Take only a part

Each part works without the others, from Python and from Rust.

| Part | Take it alone when |
|---|---|
| `Queue` | people, timers and machines all want to be heard, and nobody twice |
| `Calls` | some work runs side by side, some in order, and every piece needs one answer |
| `Line` | you keep conversations that branch and are shortened |
| `Session` | several write into one record and have to agree on the order |
| `Core` | you drive the loop yourself, without asyncio |

```python
from karyo.creature import Queue

queue = Queue()
queue.put("Shall we begin?", sender="ann")
queue.put("It is nine.", sender="timer", own_turn=True)
queue.put("I am here too.", sender="bob")
while events := queue.claim():
    print([event.content for event in events])
```

```
['Shall we begin?', 'I am here too.']
['It is nine.']
```

`Core` takes one thing that happened, gives back what it wants, and ends. It has no clock, no thread and no await in it, so the same events always give the same wants. [What a host has to do](docs/host.md) is one page.

## Inside another program

The core has no clock, no thread, no file and no network, and it depends on nothing. You call it when something has happened, and it returns what it wants. So it fits into a program that has an event loop already, and into one that has none.

Python and [Rust](rust) have objects of their own, and so do [TypeScript and JavaScript](wasm), in Node, Deno and a page. Any other language that can call C has a [C library](c/include/karyo.h) with [one written format](docs/format.md).

## What it costs

Measured with [`python/scripts/measure.py`](python/scripts/measure.py) on 26 December 2026, on an idle workstation with an Intel Xeon, Windows 11 and Python 3.13.

| | Takes |
|---|---:|
| One step of the loop | 0.7 to 1.5 µs |
| A piece of text from the model, passed on | 0.3 µs |
| A whole turn with one call, asyncio included | 0.11 ms |
| The same with a session in memory | 0.56 ms |
| A row of 2.2 KB, written to a session file | 0.04 ms |
| A new line from one of 32,000 messages | 0.8 ms |

Fifty sub-agents that each asked ten times left 3,876 rows and a file of 3.6 MB, with a journal of 8.2 MB beside it while it was open. To find out where one of them stood took 3 ms.

## What it is not

There is no model provider in it, no tool, no prompt, no timer and no screen. It will not make an agent clever. It keeps the order of things, so that the rest of your program does not have to.

Take Karyo when you want to decide everything yourself. When you want it decided well, take [KohakuTerrarium](https://github.com/Kohaku-Lab/KohakuTerrarium), a framework for complex agents with tools, plugins, sub-agents and whole teams.

## Examples

Eleven programs, each in one file, run without a key: [`python/examples/`](python/examples). [`with_a_real_model.py`](python/examples/with_a_real_model.py) asks any service that speaks the API of OpenAI.

<details>
<summary>Build it yourself</summary>

```bash
cargo test --release                  # each part alone, whole turns, random courses
cd python
python scripts/build_here.py          # builds the library
python -m unittest discover -s tests  # the same from Python, PYTHONPATH=.
python scripts/measure.py             # the table above, on your computer
```

</details>

## The name

*Káryon* is Greek for a nut, and for the stone of a fruit. Biology took the word for the nucleus of a cell: small, in the middle, and everything round it does what it says.

Apache 2.0.

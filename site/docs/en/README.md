---
title: Kernel
summary: One agent from its first line to the one that goes on after a restart. Every piece here runs without a key.
---

`Kernel` is a whole agent without the parts that are yours. You put in what happens, and `async for` tells you what it wants: ask the model, decide about a call, run a tool. You do it, and the answer goes back on the same want.

This page is about Python. [Rust](rust.md) and [TypeScript and JavaScript](typescript.md) have the same `Kernel`. [C](c.md) has the core below it, for which you write the loop yourself.

<!-- if pypi -->
```bash
pip install karyo
```

It needs Python 3.10 or later and nothing else.

<!-- end -->
## A whole agent

<!-- code: smallest.py -->

The answers of the model are written down here. A real one is an async generator, too: it gets the messages and yields text and `ToolCall`s as the service sends them. [With a real model](examples/with_a_real_model.md) has one for every service that speaks the API of OpenAI.

## What it wants

| Want | What you do | How you answer |
|---|---|---|
| `AskModel(messages)` | send the messages to the model | `want.start(want.answer_all(pieces))`, or `answer(piece)` for each and `end()` |
| `MayCall(name, args)` | decide, at once or after asking somebody | `want.run()` or `want.refuse(why)` |
| `CallTool(name, args)` | run the tool | `want.start(tools)`, or `done(result)` and `fail(why)` |
| `TurnOver(how)` | nothing: `how` is `ok`, `stopped`, `failed`, `refused` or `suspended` | |

`want.start(work)` takes a coroutine, runs it beside the loop and ends it when nobody needs it any more. What it returns is the answer. What it raises becomes an error that the model reads.

`want.start(tools)` takes all your tools, a dict of functions by their names, and runs the one that the model named with the arguments that it wrote. A wrong name or a wrong argument is an error that the model reads, too.

The pieces below use this loop again and again:

<!-- code: garden.py -->

## Somebody says something

`put` takes a message at any time, from a person, a timer or another agent.

<!-- code: talk.py -->

The second message did not wait for the tool. The call went on in the background, and its end was told when it was there. `own_turn` keeps the timer apart from what people say. What `put` returns can be awaited: it says how the turn ended.

## Which calls run, and how

The third part of the loop above is yours: `may` decides about each call.

<!-- code: tools.py -->

Calls of one answer run side by side. `ordered` keeps those apart that change something, `after=[ids]` lets one wait for others, and `background=True` lets the turn go on without it. The model reads the results in the order in which it asked.

`want.start(ask_the_user(want))` asks a person first. Only this call and what the model wrote behind it wait then.

## Stop

<!-- code: stop.py -->

A tool that is told to stop has five seconds to end, or as many as `want.start(work, patience=...)` says. Every call has a result afterwards, so that the conversation can go on.

## Back, branch and shorten

A conversation is a `Line`. It never changes: another one grows from it, and both share the messages they have in common.

<!-- code: lines.py -->

## Going on after a restart

<!-- code: keep.py -->

With a session, every step is in the file before a tool begins. No call runs a second time by itself: the model hears which ones were cut off, and `rerun` says for which it is safe to run again. Rust and Node read the same files.

## A sub-agent

A sub-agent is a second kernel in the same session, under a name of its own.

<!-- code: helper.py -->

## Deciding more

Whatever Karyo does by itself can be decided by you. With `choose=True`, for example, it asks which messages a turn takes, and the others wait:

<!-- code: choose.py -->

[What Karyo decides, and how to choose otherwise](choices.md) lists every such decision. Three programs show how far that goes: [in the way of pi](examples/in_the_way_of_pi.md), [of Claude Code](examples/in_the_way_of_claude_code.md) and [of agy](examples/in_the_way_of_agy.md).

## Read on

- [A plugin](examples/3_plugin.md): a limit, a question to the user and a changed call
- [All your own](examples/7_all_your_own.md): model, tool, timer, output and record written by you
- [The duties of a host](host.md): when you want no asyncio, or another language
- [Reference](reference/README.md): every name with its types

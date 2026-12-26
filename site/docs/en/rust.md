---
title: Rust
summary: An agent from its first line to a session in a file, on threads or on the async runtime you use.
---

`Kernel` is a whole agent without the parts that are yours. You put in what happens, and a `for` loop over it tells you what it wants: ask the model, decide about a call, run a tool. You do it, and the answer goes back on the same want. It is the `Kernel` of [Python](README.md), and it belongs to no async runtime.

<!-- if pypi -->
```bash
cargo add karyo
```

It needs Rust 1.89 or later and nothing else. [docs.rs](https://docs.rs/karyo) has every name.

<!-- end -->
## A whole agent

<!-- code: smallest.rs -->

The answers of the model are written down here. `start_thread` runs a function on a thread of its own, so that the loop goes on beside it. What a tool gives back as `Err` is an error that the model reads.

What is said is a `String` here; a type of your own with the trait `Content` can hold pictures, too.

## What it wants

| `Want` | What you do | How you answer |
|---|---|---|
| `AskModel` | send `want.messages()` to the model | `want.start_thread(model)`, which calls `want.answer(piece)` for each text and each `ToolCall` |
| `MayCall` | decide, at once or after asking somebody | `want.run()` or `want.refuse(why)` |
| `CallTool` | run the tool `want.name` with `want.args` | `want.start_thread(tool)`, or `done(result)` and `fail(why)` |
| `TurnOver` | nothing: `how` says how it ended, and `why` what it failed of | |

Others come only when `Options` asks for them: [What Karyo decides, and how to choose otherwise](choices.md).

With an async runtime, `kernel.next().await` gives the next want, and `want.start(work)` takes a function that gives back a future. The loop polls that future itself, and drops it when nobody needs it any more. Work on a thread asks `want.is_cancelled()` now and then.

## With a rule and a session

<!-- code: karyo/rust/src/bin/hero.rs -->

`my_model` and `my_tool` are yours, such as those of the first example. The session is in the file `garden`.

## Somebody says something, stops or goes back

`kernel.clone()` is the same agent, so another thread can speak to it while the loop runs.

A person speaks while a tool runs. The call goes on in the background, and the model is asked at once:

<!-- code: karyo/rust/src/bin/cases.rs#say -->

A stop. The calls of the turn are told to stop and have five seconds for it; each has a result afterwards, so that the conversation can go on:

<!-- code: karyo/rust/src/bin/cases.rs#stop -->

A new line from the first two messages, with other words behind them. The old line is still there:

<!-- code: karyo/rust/src/bin/cases.rs#back -->

And in the answer to `MayCall`, what changes something keeps its order:

<!-- code: karyo/rust/src/bin/cases.rs#order -->

`put` gives back a `Turn`, which says how the turn ended: await it, or `wait()` for it on a thread that does not run the loop.

## Going on after a restart

<!-- code: karyo/rust/src/bin/cases.rs#power -->

With a session, every step is in the file before a tool begins. Opened again, the agent goes on with what was not done when the program ended. No call runs a second time by itself: the model hears which ones were cut off, and `Kernel::builder().rerun(...)` says for which it is safe to run again. Python and Node read the same files.

For a table or a service, write the three methods of `Storage`. This is a whole one:

<!-- code: karyo/rust/src/bin/part_storage.rs -->

## With a real model

A clerk that looks up the stock, for every service that speaks the API of OpenAI. It needs `serde_json`, and `ureq` with its feature `json`.

<!-- code: karyo/rust/src/bin/clerk.rs -->

## Read on

- [What Karyo decides, and how to choose otherwise](choices.md), with the names in Rust
- [The duties of a host](host.md): for a loop of your own around `Core`, the part inside that starts no thread and reads no clock. [`steps.rs`](https://github.com/Kohaku-Lab/Karyo/blob/main/rust/examples/steps.rs) is the smallest agent on it

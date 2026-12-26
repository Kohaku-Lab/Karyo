---
title: Rust
summary: The core with a loop of your own, from the first line to a session in a file.
---

The crate has the core and its parts. It starts no thread and reads no clock: you tell `step` what happened, and it gives back at once what is to be done. The loop around it is yours, with threads as on this page or with the async runtime you use. The ready loop, `Kernel`, comes with [Python](README.md) only.

<!-- if pypi -->
```bash
cargo add karyo
```

It needs Rust 1.87 or later and nothing else. [docs.rs](https://docs.rs/karyo) has every name.

<!-- end -->
## A whole agent

<!-- code: smallest.rs -->

Carry out the wants of a step in their order. Each event has a `tag`, a number of your own that no other event has. What is said is a `String` here; a type of your own with the trait `Content` can hold pictures, too.

## What it wants

| `Want` | What you do | What you send back |
|---|---|---|
| `AskModel { request, .. }` | send `core.line()` to the model | `ModelSaid` and `ModelCalled` for each piece, then `ModelDone`, or `ModelFailed` |
| `MayCall { question, tool_call }` | decide, at once or after asking somebody | `CallDecided` with `Decision::Run` or `Decision::Refuse` |
| `CallTool { call, run, .. }` | run the tool | `ToolResult` |
| `Cancel(work)` | end that work | nothing; for a call its `ToolResult` all the same |
| `CommitRows(up_to)` | put the session on disk | `RowsCommitted` or `RowsNotCommitted` |
| `Tell(notice)` | nothing: it says what goes on, such as `TurnOver` | |

Others come only when `Options` asks for them. [The duties of a host](host.md) has all of them, and what goes wrong without an answer.

## A host to copy

The example above waits for its model and its tool. This file runs them on threads, so that a person can speak or stop at any time. It needs nothing but the crate: copy it, or write your own.

<!-- code: karyo/rust/src/host.rs -->

An agent on it says what is its own: the model, whether a call may run, and the tools.

<!-- code: karyo/rust/src/bin/hero.rs -->

`my_model` and `my_tool` are yours. `open` keeps the session in a file, see below. Where a piece on this page says `karyo_pieces`, a program with `mod host;` and `mod kept;` says `crate`.

## Somebody says something, stops or goes back

In the first two pieces, `happened` is `host.sender()`, with which any thread says what happened.

A person speaks while a tool runs. The call goes on in the background, and the model is asked at once:

<!-- code: karyo/rust/src/bin/cases.rs#say -->

A stop. Calls that run get a `Cancel`, and the conversation can go on when they have ended:

<!-- code: karyo/rust/src/bin/cases.rs#stop -->

A new line from the first two messages, with other words behind them. The old line is still there:

<!-- code: karyo/rust/src/bin/cases.rs#back -->

And in the answer to `MayCall`, what changes something keeps its order:

<!-- code: karyo/rust/src/bin/cases.rs#order -->

## A session in a file

The crate keeps a session in memory. For a file or a database, write the three methods of `Storage`. This is a whole one, with `serde_json` for its lines:

<!-- code: karyo/rust/src/kept.rs -->

`open("garden")` gives a session to go on with, `in_memory()` one that ends with the program. The host calls `core.start()` first. It goes on with what was not done when the program ended. No call runs a second time by itself: the model hears which ones were cut off. Answer each `CommitRows(up_to)` with `session.commit(up_to)`; no tool begins before its call is on disk.

## With a real model

A clerk that looks up the stock, for every service that speaks the API of OpenAI. It uses the host above, `serde_json` and `ureq` with its feature `json`.

<!-- code: karyo/rust/src/bin/clerk.rs -->

## Read on

- [What Karyo decides, and how to choose otherwise](choices.md)
- [The duties of a host](host.md): order, what never to do, and what a session needs

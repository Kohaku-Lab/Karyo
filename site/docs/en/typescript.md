---
title: TypeScript and JavaScript
summary: The core as WebAssembly with a loop of your own, in Node, Deno and a page.
---

The package has the core as WebAssembly, with its types. You tell `step` what happened, and it gives back at once what is to be done, both as plain objects. The loop around it is yours. The ready loop, `Kernel`, comes with [Python](README.md) only.

<!-- if pypi -->
```bash
npm install @kohaku-lab/karyo
```

It runs in Node, Deno and a page in the browser, and needs nothing else.

<!-- end -->
## A whole agent

<!-- code: smallest.mts -->

Save this file as `smallest.mts` in an empty folder. Then, with Node 24 or newer:

```sh
npm init -y
npm install @kohaku-lab/karyo
node smallest.mts
```

For JavaScript, name it `smallest.mjs` and leave the types out.

## What it wants

| Want | What you do | What you send back |
|---|---|---|
| `ask_model` | send `messages` to the model | `model_said` and `model_called` for each piece, then `model_done`, or `model_failed` |
| `may_call` | decide, at once or after asking somebody | `call_decided` with `{ run: {} }` or `{ refuse: why }` |
| `call_tool` | run the tool | `tool_result` |
| `cancel` | end that work | nothing; for a `call` its `tool_result` all the same |
| `commit_rows` | keep `rows` | `rows_committed` or `rows_not_committed` |
| `turn_over` | nothing: `how` says how it ended | |

Others only say what goes on, or come only when `open` is told so. [The written format](format.md) has every field, and [the duties of a host](host.md) what goes wrong without an answer.

## A host to copy

The example above waits for its model and its tool. This file runs them beside each other, so that a person can speak or stop at any time. It needs nothing but the package: copy it, or write your own.

<!-- code: karyo/typescript/host.mts -->

An agent on it says what is its own: the model, the tools, whether a call may run, and where the rows go.

<!-- code: karyo/typescript/hero.mts -->

`model` and `tools` are yours. `kept` and `keep` hold the session in a file, see below.

## Somebody says something, stops or goes back

A person speaks while a tool runs. The call goes on in the background, and the model is asked at once:

<!-- code: karyo/typescript/cases.mts#say -->

A stop. Calls that run get a `cancel`, and the conversation can go on when they have ended:

<!-- code: karyo/typescript/cases.mts#stop -->

A new line from the first two messages, with other words behind them. What `core.look().messages` gave before stays as it was:

<!-- code: karyo/typescript/cases.mts#back -->

And in the answer to `may_call`, what changes something keeps its order:

<!-- code: karyo/typescript/cases.mts#order -->

## A session

The core hands you rows as bytes, and you keep them: in a file, in a table or in the browser. This keeps them in a file with Node:

<!-- code: karyo/typescript/kept.mts -->

Give all rows to `open`. The host calls `core.start()` first. It goes on with what was not done when the program ended. No call runs a second time by itself: the model hears which ones were cut off. Answer each `commit_rows` with `rows_committed` when the rows are kept; no tool begins before that.

## In a page

`load()` looks for `karyo.wasm` beside its own script. After a bundler it may lie elsewhere: give `load` its address or its bytes. [A page without a bundler](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/page.html) is in the repository.

Call `core.free()` when an agent is not needed any more.

## With a real model

A clerk that looks up the stock, for every service that speaks the API of OpenAI. It uses the host above:

<!-- code: karyo/typescript/clerk.mts -->

## Read on

- [What Karyo decides, and how to choose otherwise](choices.md)
- [The duties of a host](host.md): order, what never to do, and what a session needs

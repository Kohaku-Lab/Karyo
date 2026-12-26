---
title: TypeScript and JavaScript
summary: An agent from its first line to a session in a file or in the browser, for Node, Deno and a page.
---

`Kernel` is a whole agent without the parts that are yours. You put in what happens, and `for await` tells you what it wants: ask the model, decide about a call, run a tool. You do it, and the answer goes back on the same want. It is the `Kernel` of [Python](README.md); the core inside is WebAssembly.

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

The answers of the model are written down here. A real one is an async generator, too: it gets the messages and yields text and `ToolCall`s as the service sends them.

## What it wants

| `want.type` | What you do | How you answer |
|---|---|---|
| `ask_model` | send `want.messages` to the model | `want.start(() => model(want.messages))`, or `answer(piece)` for each and `end()` |
| `may_call` | decide, at once or after asking somebody | `want.run()` or `want.refuse(why)` |
| `call_tool` | run the tool | `want.start(tools)`, or `done(result)` and `fail(why)` |
| `turn_over` | nothing: `how` says how it ended, and `why` what it failed of | |

Others come only when `Kernel.open` is told so: [What Karyo decides, and how to choose otherwise](choices.md).

`want.start(tools)` takes all your tools, a function for each name, and runs the one that the model named with the arguments that it wrote. What it throws becomes an error that the model reads, and so does a name that is not there. Every tool gets an `AbortSignal` behind its arguments: hand it to `fetch`, and a stop ends that, too.

## With a rule and a session

<!-- code: karyo/typescript/hero.mts -->

`model` and `tools` are yours, such as those of the first example. The session is in the file `garden`.

## Somebody says something, stops or goes back

A person speaks while a tool runs. The call goes on in the background, and the model is asked at once:

<!-- code: karyo/typescript/cases.mts#say -->

A stop. The calls of the turn are told to stop and have five seconds for it; each has a result afterwards, so that the conversation can go on:

<!-- code: karyo/typescript/cases.mts#stop -->

A new line from the first two messages, with other words behind them. What `kernel.line` gave before stays as it was:

<!-- code: karyo/typescript/cases.mts#back -->

And in the answer to `may_call`, what changes something keeps its order:

<!-- code: karyo/typescript/cases.mts#order -->

What `put` gives back can be awaited: it says how the turn ended.

## Going on after a restart

<!-- code: karyo/typescript/cases.mts#power -->

With a storage, every step is kept before a tool begins. Opened again, the agent goes on with what was not done when the program ended. No call runs a second time by itself: the model hears which ones were cut off, and the option `rerun` says for which it is safe to run again.

| Storage | From | Where |
|---|---|---|
| `FileStorage` | `@kohaku-lab/karyo/node` | a file, which Python and Rust read too |
| `PageStorage` | `@kohaku-lab/karyo/page` | the IndexedDB of a browser |
| `MemoryStorage` | `@kohaku-lab/karyo` | gone with the program |

For a table or a service, write two methods. This is a whole one:

<!-- code: karyo/typescript/parts/storage.mts -->

## In a page

`Kernel.open()` looks for `karyo.wasm` beside its own script. After a bundler it may lie elsewhere: `Kernel.open({ karyo: await load(address) })`, with `load` from the same package. One page at a time writes to a session of `PageStorage`; another one is refused. Call `await kernel.close()` when an agent is not needed any more.

## With a real model

A clerk that looks up the stock, for every service that speaks the API of OpenAI:

<!-- code: karyo/typescript/clerk.mts -->

## Read on

- [What Karyo decides, and how to choose otherwise](choices.md), with the names in TypeScript
- [The duties of a host](host.md): for a loop of your own around `Core`, which takes one step and gives back a list of wants. [`steps.ts`](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/steps.ts) is the smallest agent on it

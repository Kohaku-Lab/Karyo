---
title: "Take only a part"
summary: "The queue, the calls, the conversation and the record by themselves."
---

Each part works without the others, from Python and from Rust.

| Part | Take it alone when |
|---|---|
| `Queue` | people, timers and machines all want to be heard, and nobody twice |
| `Calls` | some work runs side by side, some in order, and every piece needs one answer |
| `Line` | you keep conversations that branch and are shortened |
| `Session` | several write into one record and have to agree on the order |
| `Core` | you drive the loop yourself, without asyncio. TypeScript has this one too: [`steps.ts`](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/steps.ts), and in Rust [`steps.rs`](https://github.com/Kohaku-Lab/Karyo/blob/main/rust/examples/steps.rs) |

<!-- pieces: queue -->

`Core` takes one thing that happened, gives back what it wants, and ends. It has no clock, no thread and no await in it, so the same events always give the same wants. [What a host has to do](host.md) is one page.

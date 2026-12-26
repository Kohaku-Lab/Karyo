# Karyo for JavaScript and TypeScript

The kernel of an agent: what happened goes in, a list of what it wants done comes out. This is the kernel as WebAssembly with a small
face, for Node, Deno and a page. It has no dependencies.

```
npm install @kohaku-lab/karyo
```

```ts
import { load } from "@kohaku-lab/karyo";

const core = (await load()).open();
for (const want of core.step({ type: "event", content: "How is the fern?" })) {
  if (want.type === "ask_model") {
    // Send want.messages to your model, and say what came of it:
    // core.step({ type: "model_said", request: want.request, content: "It is dry." }, { type: "model_done", request: want.request })
  }
}
```

[A whole one](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/smallest.ts) with a tool, and
[one in a page](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/page.html).
[Every input and want](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md), and
[what a host has to do](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/host.md). `load` takes the bytes, a compiled module or an address of `karyo.wasm` when it
does not lie beside the script, as after a bundler. Call `free()` when an agent is not needed any more. A step throws `Misuse` or
`Unreadable`, with `at`, the input it is about.

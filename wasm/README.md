# Karyo for JavaScript and TypeScript

The kernel of an agent: what happened goes in, what it wants done comes out. This is the kernel as WebAssembly, for Node, Deno, Bun and
a page. It has no dependencies.

```
npm install @kohaku-lab/karyo
```

```ts
import { Kernel } from "@kohaku-lab/karyo";
import { FileStorage } from "@kohaku-lab/karyo/node"; // in a page: PageStorage, from "@kohaku-lab/karyo/page"

const kernel = await Kernel.open({ storage: new FileStorage("garden"), retry: true }); // or without them
kernel.put("How is the fern?");
for await (const want of kernel) {
  if (want.type === "ask_model") want.start(() => model(want.messages)); // an async generator of texts and ToolCalls
  if (want.type === "may_call") want.run(); // or refuse, or ask somebody first
  if (want.type === "call_tool") want.start((signal) => tool(want.name, want.args, signal));
  if (want.type === "turn_over") break;
}
```

`if (!answer.ok) throw answer;` is all that a request needs: the kernel sees from the status, or from the fault of a lost line, whether waiting may
help, and with `retry` it asks again by itself. When a turn fails, `turn_over` says `why`. `kernel.stop()` ends a turn and gives back the calls that go on in
the background; `kernel.stopAll()` ends those too. [Five programs](https://github.com/Kohaku-Lab/Karyo/tree/main/examples) begin with the smallest and end with one that is killed and goes on.

## One step at a time

Under the kernel lies `Core`, which has no loop:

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

# Karyo for TypeScript and JavaScript

Karyo is a library that runs the loop of an agent: ask the model, run the tool calls it makes, send the results back, ask again. This is the package for Node, Deno and browsers, built from Rust to WebAssembly, without dependencies.

It never calls a model or runs a tool itself. You give it what happened, and it gives back a list of **wants**: ask the model, may this call run, run this tool. It keeps the order of the calls, stopping, messages that arrive while a tool runs, branches of the conversation and the record to go on from.

```
npm install @kohaku-lab/karyo
```

A whole agent, with a stand-in for the model. Node 24 runs it as it is.

<!-- code: wasm/examples/smallest.ts -->
```ts
/** The smallest whole agent: a model, one tool, one message. */
import { load } from "@kohaku-lab/karyo";
import type { Input, Message } from "@kohaku-lab/karyo";

/** Stands in for your model service: it asks for the tool, then answers. */
function model(messages: Message[], request: number): Input {
  return messages.at(-1)!.role === "user"
    ? { type: "model_called", request, tool_call: { id: "a", name: "look", args: { at: "fern" } } }
    : { type: "model_said", request, content: "It is dry." };
}

const look = (_args: unknown) => "dry";

const core = (await load()).open();
const wants = core.step({ type: "event", content: "How is the fern?" });
for (let want = wants.shift(); want !== undefined; want = wants.shift()) {
  switch (want.type) {
    case "ask_model": {
      const { request, messages } = want;
      wants.push(...core.step(model(messages, request), { type: "model_done", request }));
      break;
    }
    case "may_call": // may this call run? yes, as the model wrote it
      wants.push(...core.step({ type: "call_decided", question: want.question, decision: { run: {} } }));
      break;
    case "call_tool":
      wants.push(...core.step({ type: "tool_result", call: want.call, content: look(want.run.args) }));
      break;
  }
}
for (const message of core.look().messages) console.log(message.role.padEnd(10) + (message.content ?? "(tool call: look)"));
core.free();
```

The package has no async loop of its own, no parts to use alone and no file store: you call `step` in your loop, and with the option `rows` the session hands you its rows to keep.

[One in a page](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/page.html). `load` takes the bytes, a compiled module or an address of `karyo.wasm` when it does not lie beside the script, as after a bundler. Call `free()` when an agent is not needed any more. A step throws `Misuse` or `Unreadable`, with `at`, the input it is about.

[Every input and want](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md) and [what a host has to do](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/host.md). Karyo is also there for [Python, Rust and C](https://github.com/Kohaku-Lab/Karyo).

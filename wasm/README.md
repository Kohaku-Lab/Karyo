# Karyo for TypeScript and JavaScript

Karyo is a library that runs the loop of an agent: ask the model, run the tool calls it makes, send the results back, ask again. This is the package for Node, Deno and browsers, built from Rust to WebAssembly, without dependencies.

It never calls a model or runs a tool itself. You give it what happened, and it gives back a list of **wants**: ask the model, may this call run, run this tool. It keeps the order of the calls, stopping, messages that arrive while a tool runs, branches of the conversation and the record to go on from.

```
npm install @kohaku-lab/karyo
```

A whole agent, with a stand-in for the model.

Save this as `smallest.mts` in an empty folder:

<!-- code: wasm/examples/smallest.ts -->
```ts
/** The smallest whole agent: a model, one tool, one message. */
import { load } from "@kohaku-lab/karyo";
import type { Input, Message } from "@kohaku-lab/karyo";

/** Your model service goes here. This one calls the tool, then answers. */
function model(messages: Message[], request: number): Input {
  if (messages.at(-1)!.role !== "user") {
    return { type: "model_said", request, content: "It is dry." };
  }
  const tool_call = { id: "a", name: "look", args: { at: "fern" } };
  return { type: "model_called", request, tool_call };
}

const look = (_args: unknown) => "dry";

const core = (await load()).open();
const wants = core.step({ type: "event", content: "How is the fern?" });
let want;
while ((want = wants.shift())) {
  switch (want.type) {
    case "ask_model": {
      const { request, messages } = want;
      const said = model(messages, request);
      wants.push(...core.step(said, { type: "model_done", request }));
      break;
    }
    case "may_call": {
      // May this call run? Yes, as the model wrote it.
      const { question } = want;
      const decision = { run: {} };
      wants.push(...core.step({ type: "call_decided", question, decision }));
      break;
    }
    case "call_tool": {
      const { call, run } = want;
      const content = look(run.args);
      wants.push(...core.step({ type: "tool_result", call, content }));
      break;
    }
  }
}
for (const message of core.look().messages) {
  const text = message.content ?? "(tool call: look)";
  console.log(message.role.padEnd(10) + text);
}
core.free();
```

Then, in that folder, with Node 24 or newer:

<!-- run: typescript -->
```sh
npm init -y
npm install @kohaku-lab/karyo
node smallest.mts
```

The last one prints:

<!-- prints -->
```text
user      How is the fern?
assistant (tool call: look)
tool      dry
assistant It is dry.
```

The package has no async loop of its own, no parts to use alone and no file store: you call `step` in your loop, and with the option `rows` the session hands you its rows to keep.

[One in a page](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/page.html). `load` takes the bytes, a compiled module or an address of `karyo.wasm` when it does not lie beside the script, as after a bundler. Call `free()` when an agent is not needed any more. A step throws `Misuse` or `Unreadable`, with `at`, the input it is about.

[Every input and want](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md) and [what a host has to do](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/host.md). Karyo is also there for [Python, Rust and C](https://github.com/Kohaku-Lab/Karyo).

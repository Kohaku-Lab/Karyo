# Karyo for TypeScript and JavaScript

Karyo is a library that runs the loop of an agent: ask the model, run the tool calls it makes, send the results back, ask again. This is the package for Node, Deno and browsers, built from Rust to WebAssembly, without dependencies.

It never calls a model or runs a tool itself. It gives your code one request at a time, called a **want**: ask the model, may this call run, run this tool, the turn is over. It keeps the order of the calls, stopping, messages that arrive while a tool runs, branches of the conversation and the record to go on from.

```
npm install @kohaku-lab/karyo
```

A whole agent, with a stand-in for the model.

Save this as `smallest.mts` in an empty folder:

<!-- code: wasm/examples/smallest.ts -->
```ts
/** The smallest whole agent: a model, one tool, one message. */
import { Kernel, ToolCall } from "@kohaku-lab/karyo";
import type { Message } from "@kohaku-lab/karyo";

/** Your model service goes here. This one calls the tool, then answers. */
async function* model(messages: Message[]) {
  if (messages.at(-1)!.role === "user") {
    yield new ToolCall("a", "look", { at: "fern" });
  } else {
    yield "It is dry.";
  }
}

const tools = {
  look: async (_: { at: string }) => "dry",
};

const kernel = await Kernel.open();
kernel.put("How is the fern?");
for await (const want of kernel) {
  if (want.type === "ask_model") want.start(() => model(want.messages));
  if (want.type === "may_call") want.run(); // may this call run? yes
  if (want.type === "call_tool") want.start(tools);
  if (want.type === "turn_over") break;
}
for (const message of kernel.line) {
  const text = message.content ?? "(tool call: look)";
  console.log(message.role.padEnd(10) + text);
}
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

`want.start(tools)` runs the tool that the model named with the arguments that it wrote. A wrong name or argument, and whatever the tool throws, is told to the model.

## Keep the conversation, and ask again

```ts
import { FileStorage } from "@kohaku-lab/karyo/node"; // in a page: PageStorage, from "@kohaku-lab/karyo/page"

const kernel = await Kernel.open({ storage: new FileStorage("garden"), retry: true });
```

With a storage the agent goes on where it stood when the program was killed. With `retry` a request that failed is made again when waiting may help: `if (!answer.ok) throw answer;` is all that your model function needs for that. When a turn fails, `turn_over` has `why`, and `fault`, what was thrown.

`kernel.stop()` ends a turn, but not its calls in the background, which it gives back; `kernel.stopAll()` ends those too.

[Five programs](https://github.com/Kohaku-Lab/Karyo/tree/main/examples) go from the smallest to one that is killed and goes on, and [one is a page](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/page.html). [What Karyo decides, and how to choose otherwise](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/choices.md).

## One step at a time

Under `Kernel` lies `Core`, which has no loop: you call `step`, and with the option `rows` it hands you the rows to keep. [The same agent that way](https://github.com/Kohaku-Lab/Karyo/blob/main/wasm/examples/steps.ts). `load` takes the bytes, a compiled module or an address of `karyo.wasm` when it does not lie beside the script, as after a bundler. Call `free()` when an agent is not needed any more. A step throws `Misuse` or `Unreadable`, with `at`, the input it is about.

[Every input and want](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md) and [what a host has to do](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/host.md). Karyo is also there for [Python, Rust and C](https://github.com/Kohaku-Lab/Karyo).

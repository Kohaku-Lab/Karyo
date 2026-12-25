/** What a step costs through WebAssembly: a piece of text, a round with a call, a long conversation. */
import { statSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { readFileSync } from "node:fs";

import { load } from "../dist/index.js";
import type { Core, Want } from "../dist/index.js";

const file = new URL("../dist/karyo.wasm", import.meta.url);
console.log(`${(statSync(file).size / 1024).toFixed(0)} KB, ${(gzipSync(readFileSync(file)).length / 1024).toFixed(0)} KB gzipped`);

const karyo = await load();
const RESULT = "a line of a file that a tool has read, about as long as this\n".repeat(35);

function time(what: string, count: number, work: () => void): void {
  const begin = performance.now();
  for (let i = 0; i < count; i++) work();
  console.log(`${what}: ${(((performance.now() - begin) * 1000) / count).toFixed(2)} microseconds`);
}

function requestOf(wants: Want[]): number {
  for (const want of wants) if (want.type === "ask_model") return want.request;
  throw new Error("the model is not asked");
}

function round(core: Core, request: number, call: number): number {
  const run = { name: "read", args: { path: "a" } };
  core.step({ type: "model_called", request, call: { id: `c${call}`, ...run }, decision: { run } }, { type: "model_done", request });
  return requestOf(core.step({ type: "tool_result", call, content: RESULT }));
}

const core = karyo.open();
let request = requestOf(core.step({ type: "event", content: "Go." }));
time("a piece of text", 200_000, () => core.step({ type: "model_said", request, text: "a word " }));

const other = karyo.open();
request = requestOf(other.step({ type: "event", content: "Go." }));
let call = 0;
for (const messages of [20, 200, 2000]) {
  while (call < messages / 2) request = round(other, request, ++call);
  time(`a round with one call, ${messages} messages, ${((messages / 2) * RESULT.length) >> 10} KB`, 5, () => (request = round(other, request, ++call)));
}

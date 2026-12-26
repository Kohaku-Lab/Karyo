/** The courses that every door has to pass, through WebAssembly, and what only this door has. */
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { Broken, Karyo, load, Misuse, pack, unpack, Unreadable } from "../dist/index.js";
import type { Content, Core, Input, Options, Start } from "../dist/index.js";

const FOLDER = new URL("../../courses/", import.meta.url);
const NAMES = ["", "loop/"].flatMap((folder) => readdirSync(new URL(folder, FOLDER)).filter((name) => name.endsWith(".json")).map((name) => folder + name));
const karyo = await load();

/** JSON with `$bytes` and `$packed` as what they stand for. */
function real(one: any): any {
  if (Array.isArray(one)) return one.map(real);
  if (one === null || typeof one !== "object") return one;
  if ("$bytes" in one) return Uint8Array.from(Buffer.from(one.$bytes, "hex"));
  if ("$packed" in one) return pack(real(one.$packed)).slice();
  return Object.fromEntries(Object.entries(one).map(([name, value]) => [name, real(value)]));
}

test("it answers as the courses say", () => {
  let steps = 0;
  for (const name of NAMES) {
    const course = JSON.parse(readFileSync(new URL(name, FOLDER), "utf-8"));
    let core: Core | undefined;
    for (const [at, step] of course.steps.entries()) {
      const what = Object.keys(step)[0]!;
      const given = real(step[what]) ?? undefined;
      let out: unknown;
      let fails: string | undefined;
      let which: number | undefined;
      try {
        if (what === "open") out = (core = karyo.open(given as Options)).resumePoint;
        else if (what === "start") out = core!.start(given as Start);
        else if (what === "look") out = core!.look();
        else if (Array.isArray(given)) out = core!.step(...(given as Input[]));
        // A single map is no list: the face cannot say that.
        else [out, fails] = [[], "unreadable"];
      } catch (fault) {
        if (fault instanceof Misuse || fault instanceof Unreadable) which = fault.at;
        if (fault instanceof Misuse) [out, fails] = [what === "start" ? undefined : fault.wants, "misuse"];
        else if (fault instanceof Unreadable) [out, fails] = [what === "open" ? undefined : [], "unreadable"];
        else throw fault;
      }
      assert.equal(fails, step.fails, `${name}, step ${at}`);
      assert.equal(which, step.at, `${name}, step ${at}: which input`);
      assert.deepEqual(out, real(step.out), `${name}, step ${at}`);
      steps++;
    }
    core?.free();
  }
  assert.ok(steps > 100);
});

test("every value comes back as it went in", () => {
  const text = (count: number) => "字".repeat(count);
  const values: Content[] = [0, 127, 128, 255, 256, 65535, 65536, 2 ** 32, 2 ** 53 - 1, 2n ** 53n, 2n ** 64n - 1n, -1, -32, -33, -128, -129, -32769, -(2 ** 31) - 1, -(2n ** 63n), 1.5, 1e300, null, true, false, "", text(10), text(11), text(90), text(30000), new Uint8Array(300), Array(16).fill(1), { __proto__x: 1 }, JSON.parse('{"__proto__": 1}')];
  for (const one of values) assert.deepEqual(unpack(pack(one)), one);
  // Written out by hand, for both halves may be wrong together.
  assert.deepEqual([...pack({ a: [1, -1, 300, "é"], b: undefined })], [0x81, 0xa1, 0x61, 0x94, 1, 0xff, 0xcd, 1, 44, 0xa2, 0xc3, 0xa9]);
});

test("many cores live beside each other while the memory grows", () => {
  const cores = Array.from({ length: 200 }, () => karyo.open({ rows: [] }));
  const long = "word ".repeat(20_000);
  cores.forEach((core, at) => {
    const [, ask] = core.step({ type: "event", content: `${at} ${long}` });
    assert.equal(ask?.type, "ask_model");
  });
  cores.forEach((core, at) => assert.equal(core.look().messages[0]?.content, `${at} ${long}`));
  cores.forEach((core) => core.free());
  assert.throws(() => cores[0]!.look(), Unreadable);
});

/** The functions of the module themselves, for bytes that the face would not send. */
async function bare(): Promise<any> {
  const file = readFileSync(new URL("../dist/karyo.wasm", import.meta.url));
  return (await WebAssembly.instantiate(file)).instance.exports;
}

test("damaged bytes are an error and never a fault", async () => {
  const has = await bare();
  const good: Uint8Array[] = [];
  for (const name of NAMES) {
    const { steps } = JSON.parse(readFileSync(new URL(name, FOLDER), "utf-8"));
    for (const step of steps) if (step.open ?? step.step) good.push(pack(real(step.open ?? step.step)).slice());
  }
  let seed = 7;
  const roll = (sides: number) => (seed = (Math.imul(seed, 1103515245) + 12345) >>> 0) % 65521 % sides;
  const place = has.karyo_reserve(4);
  const ends = [0, 0, 0, 0];
  for (let i = 0; i < 20_000; i++) {
    const bytes = good[roll(good.length)]!.slice(0, roll(3) === 0 ? roll(400) : undefined);
    for (let n = roll(4); n > 0 && bytes.length > 0; n--) bytes[roll(bytes.length)] = roll(3) === 0 ? 0xc4 + roll(28) : roll(256);
    const at = has.karyo_reserve(bytes.length);
    new Uint8Array(has.memory.buffer).set(bytes, at);
    ends[has.karyo_open(at, bytes.length, place)]!++;
    has.karyo_free(new DataView(has.memory.buffer).getUint32(place, true));
    has.karyo_open(0, 0, place);
    const one = new DataView(has.memory.buffer).getUint32(place, true);
    ends[has.karyo_step(one, at, bytes.length)]!++;
    has.karyo_look(one);
    has.karyo_free(one);
    has.karyo_release(at, bytes.length);
  }
  assert.equal(ends[3], 0);
  assert.ok(ends[0]! > 1000 && ends[2]! > 1000, `${ends}`);
  assert.ok(has.memory.buffer.byteLength < 32 << 20, `${has.memory.buffer.byteLength} bytes of memory`);
});

test("a fault ends one core and no other", async () => {
  const has = await bare();
  let breaks = false;
  const step = (one: number, at: number, length: number) => has.karyo_step(one, breaks ? 0xfffffff0 : at, length);
  const own = new Karyo({ exports: { ...has, karyo_step: step } } as WebAssembly.Instance);
  const [one, other] = [own.open(), own.open()];
  const hello: Input = { type: "event", content: "Hello." };
  breaks = true;
  assert.throws(() => one!.step(hello), Broken);
  breaks = false;
  assert.throws(() => one!.step(hello), Broken);
  assert.throws(() => one!.look(), Broken);
  one!.free();
  assert.equal(other!.step(hello).length, 2);
  other!.free();
});

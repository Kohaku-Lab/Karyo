/** The courses that every door has to pass, through WebAssembly, and what only this door has. */
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { load, Misuse, pack, unpack, Unreadable } from "../dist/index.js";
import type { Content, Core, Input, Options, Start } from "../dist/index.js";

const FOLDER = new URL("../../courses/", import.meta.url);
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
  for (const name of readdirSync(FOLDER).filter((name) => name.endsWith(".json"))) {
    const course = JSON.parse(readFileSync(new URL(name, FOLDER), "utf-8"));
    let core: Core | undefined;
    for (const [at, step] of course.steps.entries()) {
      const what = Object.keys(step)[0]!;
      const given = real(step[what]) ?? undefined;
      let out: unknown;
      let fails: string | undefined;
      try {
        if (what === "open") out = (core = karyo.open(given as Options)).resumePoint;
        else if (what === "start") out = core!.start(given as Start);
        else if (what === "look") out = core!.look();
        else if (Array.isArray(given)) out = core!.step(...(given as Input[]));
        // A single map is no list: the face cannot say that.
        else [out, fails] = [[], "unreadable"];
      } catch (fault) {
        if (fault instanceof Misuse) [out, fails] = [what === "start" ? undefined : fault.wants, "misuse"];
        else if (fault instanceof Unreadable) [out, fails] = [what === "open" ? undefined : [], "unreadable"];
        else throw fault;
      }
      assert.equal(fails, step.fails, `${name}, step ${at}`);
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

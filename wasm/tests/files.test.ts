/** A session in one file, which Rust, Python and Node write alike. See docs/format.md. */
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { open } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { Kernel, ToolCall } from "../dist/index.js";
import type { KeptRow } from "../dist/index.js";
import { FileStorage } from "../dist/node.js";

const FILES = new URL("../../courses/files/", import.meta.url);
const folder = mkdtempSync(join(tmpdir(), "karyo-files-"));
process.on("exit", () => rmSync(folder, { recursive: true, force: true }));
let count = 0;
const fresh = () => join(folder, String(++count));
const row = (no: number, length = 40): KeptRow => ({ no, name: no === 0 ? "" : "a", bytes: new Uint8Array(length).fill(no + 1) });
const numbers = async (storage: FileStorage) => (await storage.rows()).map((one) => one.no);

/** The conversation that the files in `courses/files` have. */
async function talk(kernel: Kernel): Promise<unknown> {
  const over = kernel.put("Dig a hole.");
  for await (const want of kernel) {
    if (want.type === "ask_model") {
      if (want.messages.length === 1) {
        want.answer("With pleasure. ");
        want.answer(new ToolCall("a", "dig", { deep: 2, wide: 0.5 }));
      } else want.answer("There it is: 洞.");
      want.end();
    }
    if (want.type === "may_call") want.run();
    if (want.type === "call_tool") want.done(["a hole", null, true, -7, 2 ** 40]);
    if (want.type === "turn_over") break;
  }
  return over;
}

if (process.env.KARYO_RECORD) {
  const path = new URL("node.karyo", FILES);
  rmSync(path, { force: true });
  const kernel = await Kernel.open({ storage: new FileStorage(new URL(path).pathname.replace(/^\/(?=\w:)/, "")) });
  await talk(kernel);
  await kernel.close();
}

test("the bytes are those of the description", async () => {
  const course = JSON.parse(readFileSync(new URL("bytes.json", FILES), "utf-8"));
  const path = fresh();
  const storage = new FileStorage(path);
  assert.deepEqual(await storage.rows(), []);
  for (const batch of course.batches) {
    await storage.write(batch.map(([no, name, bytes]: any) => ({ no: no === "" ? 0 : no, name: no === "" ? "" : name, bytes: Uint8Array.from(Buffer.from(bytes.$bytes, "hex")) })));
  }
  assert.equal(readFileSync(path).toString("hex"), course.file);
  const kept = new Map((await new FileStorage(path).rows()).map((one) => [one.no, [one.no, one.name, Buffer.from(one.bytes).toString("hex")]]));
  assert.deepEqual(kept.get(0), [0, "", course.format]);
  kept.delete(0);
  assert.deepEqual([...kept.values()].sort((a, b) => Number(a[0]) - Number(b[0])), course.rows);
  await storage.close();
});

test("the files of all languages go on here", async () => {
  const lines: unknown[] = [];
  for (const language of ["rust", "python", "node"]) {
    const path = fresh();
    writeFileSync(path, readFileSync(new URL(`${language}.karyo`, FILES)));
    const kernel = await Kernel.open({ storage: new FileStorage(path) });
    lines.push(kernel.line.map((one) => [one.role, one.content]));
    const over = kernel.put("And now?");
    const { value: ask } = await kernel[Symbol.asyncIterator]().next();
    ask.answer("Rest.");
    ask.end();
    assert.equal(await over, "ok");
    await kernel.close();
    const read = await Kernel.open({ storage: new FileStorage(path), start: false });
    assert.deepEqual(read.line.slice(-2).map((one) => one.content), ["And now?", "Rest."], language);
    await read.close();
  }
  assert.deepEqual(lines[0], lines[1]);
  assert.deepEqual(lines[0], lines[2]);
  assert.deepEqual((lines[0] as unknown[])[2], ["tool", ["a hole", null, true, -7, 2 ** 40]]);
});

/** Three batches, and where each ends. */
async function three(path: string): Promise<[whole: Buffer, ends: number[]]> {
  const storage = new FileStorage(path);
  await storage.rows();
  const ends: number[] = [];
  for (const no of [0, 1, 2]) {
    await storage.write([row(no)]);
    ends.push(readFileSync(path).length);
  }
  await storage.close();
  return [readFileSync(path), ends];
}

test("wherever the power fails the batches before are there and it goes on", async () => {
  const path = fresh();
  const [whole, ends] = await three(path);
  for (const fill of [0, 1000]) {
    for (let cut = 0; cut < whole.length; cut += fill === 0 ? 1 : 7) {
      const bytes = Buffer.concat([whole.subarray(0, cut), Buffer.alloc(fill)]);
      writeFileSync(path, bytes);
      const storage = new FileStorage(path);
      const count = ends.filter((end) => end <= cut).length;
      const all = [...Array(count + 2).keys()];
      assert.deepEqual(await numbers(storage), all.slice(0, count), `cut at ${cut}`);
      assert.deepEqual(readFileSync(path), bytes, "to read changes nothing");
      await storage.write([row(count, 9)]);
      await storage.write([row(count + 1, 9)]);
      await storage.close();
      const again = new FileStorage(path);
      assert.deepEqual(await numbers(again), all, `cut at ${cut}`);
    }
  }
});

test("what was whole once is not passed over", async () => {
  const path = fresh();
  const [whole, ends] = await three(path);
  for (let at = 0; at < ends[1]!; at++) {
    const bytes = Buffer.from(whole);
    bytes[at]! ^= 0x10;
    writeFileSync(path, bytes);
    const expected = at < 6 ? /no session of Karyo/ : at < 8 ? /of a later Karyo/ : new RegExp(`damaged at byte ${at < ends[0]! ? 8 : ends[0]}:`);
    await assert.rejects(new FileStorage(path).rows(), expected, `at ${at}`);
    assert.deepEqual(readFileSync(path), bytes);
  }
});

test("who has not read what another wrote is refused from then on", async () => {
  const path = fresh();
  await three(path);
  const [one, other] = [new FileStorage(path), new FileStorage(path)];
  await Promise.all([one.rows(), other.rows()]);
  await one.write([row(3)]);
  for (let i = 0; i < 2; i++) await assert.rejects(other.write([row(3, 7)]), /another program/);
  await assert.rejects(other.rows(), /another program/);
  await one.write([row(4)]);
  // Opened again it has read what is there.
  await other.close();
  assert.deepEqual(await numbers(other), [0, 1, 2, 3, 4]);
  await other.write([row(5)]);
  await assert.rejects(one.write([row(5)]), /another program/);
  await Promise.all([one.close(), other.close()]);
});

test("of two that write at the same moment one wins and the other knows", async () => {
  for (let round = 0; round < 60; round++) {
    const path = fresh();
    if (round % 2 === 0) await three(path);
    const all = [new FileStorage(path), new FileStorage(path)];
    await Promise.all(all.map((one) => one.rows()));
    const write = async (storage: FileStorage, mark: number) => {
      let kept = 0;
      for (const no of [10, 11, 12]) {
        try {
          await storage.write([{ no, name: "both", bytes: Uint8Array.of(mark) }]);
          kept++;
        } catch (why) {
          assert.match(String(why), /another program/);
        }
      }
      return kept;
    };
    const kept = await Promise.all(all.map(write));
    assert.deepEqual([...kept].sort(), [0, 3]);
    const found = (await new FileStorage(path).rows()).filter((one) => one.no >= 10);
    assert.deepEqual(found.map((one) => one.bytes[0]), Array(3).fill(kept.indexOf(3)));
    await Promise.all(all.map((one) => one.close()));
  }
});

test("a second program is refused until the first was killed", async () => {
  const path = fresh();
  const program = `
    import { Kernel } from ${JSON.stringify(new URL("../dist/index.js", import.meta.url))};
    import { FileStorage } from ${JSON.stringify(new URL("../dist/node.js", import.meta.url))};
    await Kernel.open({ storage: new FileStorage(process.argv[2]) });
    console.log("it has it");
    setInterval(() => {}, 1000);`;
  // Deno takes a program in a file only.
  const file = `${path}.mjs`;
  writeFileSync(file, program);
  const running = spawn(process.execPath, [file, path], { stdio: ["ignore", "pipe", "inherit"] });
  await once(running.stdout!, "data");
  const open = (name?: string) => Kernel.open({ storage: new FileStorage(path), name });
  await assert.rejects(open(), new RegExp(`process ${running.pid} .* has it open`));
  running.kill("SIGKILL");
  await once(running, "exit");
  const kernel = await open();
  await assert.rejects(open("other"), /this program has it open already/);
  await kernel.close();
  await (await open()).close();
  assert.equal(existsSync(`${path}.lock`), false);
});

test("a disk without room", async (t) => {
  const path = fresh();
  const storage = new FileStorage(path);
  await storage.rows();
  await storage.write([row(0)]);
  const before = readFileSync(path);
  const handle = await open(path);
  const kind = Object.getPrototypeOf(handle);
  await handle.close();
  // Each of these is what a system may do: nothing, a part, everything and then no promise.
  const real = { append: kind.appendFile, cut: kind.truncate, sync: kind.datasync };
  const no = () => Promise.reject(Object.assign(new Error("no space left on device"), { code: "ENOSPC" }));
  let last = 0;
  for (const takes of [0, 10, 30, 1000]) {
    for (const cuts of [true, false]) {
      const append = t.mock.method(kind, "appendFile", async function (this: unknown, bytes: Uint8Array) {
        await real.append.call(this, bytes.subarray(0, takes));
        if (takes < bytes.length) await no();
      });
      const sync = t.mock.method(kind, "datasync", no);
      const cut = cuts ? undefined : t.mock.method(kind, "truncate", no);
      const size = readFileSync(path).length;
      for (let i = 0; i < 2; i++) await assert.rejects(storage.write([row(last + 1)]), /no space left/);
      if (cuts) assert.equal(readFileSync(path).length, size, "nothing of it stays");
      [append, sync, cut].forEach((one) => one?.mock.restore());
      await storage.write([row(++last)]);
      assert.deepEqual([...new Set(await numbers(new FileStorage(path)))], [...Array(last + 1).keys()], `${takes} ${cuts}`);
    }
  }
  assert.deepEqual(readFileSync(path).subarray(0, before.length), before);
  await storage.close();
});

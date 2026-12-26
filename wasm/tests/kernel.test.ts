/** What a program relies on: the cases of `Kernel` in python/tests. */
import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate, setTimeout as sleep } from "node:timers/promises";

import { AskModel, CallTool, Kernel, MemoryStorage, Misuse, Temporary, ToolCall } from "../dist/index.js";
import type { Content, KernelOptions, KernelWant, KeptRow, Notice, Storage } from "../dist/index.js";

type Piece = string | ToolCall;

function later<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => (resolve = done));
  return { promise, resolve };
}

const contents = (kernel: Kernel) => kernel.line.map((one) => one.content ?? "-");

/** Run the loop: the answers in their order, everything allowed. */
async function bus(kernel: Kernel, answers: Piece[][], tool: (want: CallTool, signal: AbortSignal) => unknown = () => null, patience?: number): Promise<void> {
  for await (const want of kernel) {
    if (want.type === "ask_model") {
      const pieces = answers.shift()!;
      want.start(async function* () {
        yield* pieces;
      });
    }
    if (want.type === "may_call") want.run();
    if (want.type === "call_tool") want.start((signal) => tool(want, signal), { patience });
  }
}

async function next<T extends KernelWant["type"]>(kernel: Kernel, type: T): Promise<Extract<KernelWant, { type: T }>> {
  const { value } = await kernel[Symbol.asyncIterator]().next();
  assert.equal(value.type, type);
  return value;
}

/** It refuses the writes with these numbers. */
class Moody extends MemoryStorage {
  writes = 0;
  refused: Set<number>;

  constructor(refused: Iterable<number> = []) {
    super();
    this.refused = new Set(refused);
  }

  override async write(rows: KeptRow[]): Promise<void> {
    if (this.refused.has(++this.writes)) throw new Error("no room");
    await super.write(rows);
  }

  async has(what: string): Promise<boolean> {
    return (await this.rows()).some((row) => Buffer.from(row.bytes).includes(what));
  }
}

test("a call that does not stop holds up nobody for long", async () => {
  const kernel = await Kernel.open();
  const [begins, ends] = [later<void>(), later<string>()];
  const tool = () => (begins.resolve(), ends.promise);
  void bus(kernel, [[new ToolCall("a", "work")], ["Done."]], tool, 10);
  const turn = kernel.put("work");
  await begins.promise;
  kernel.stop();
  assert.equal(await turn, "stopped");
  assert.equal(await kernel.put("and now?"), "ok");
  assert.match(String(contents(kernel)[2]), /still running/);
  let quiet = false;
  const done = kernel.allDone().then(() => (quiet = true));
  await setImmediate();
  assert.equal(quiet, false);
  ends.resolve("late");
  await done;
  await kernel.close();
});

test("a stop before anybody took the call", async () => {
  const kernel = await Kernel.open();
  let closed = false;
  const turn = kernel.put("work");
  const ask = await next(kernel, "ask_model");
  ask.start(async function* (signal) {
    try {
      yield new ToolCall("a", "work");
      await sleep(3_600_000, undefined, { signal });
    } finally {
      closed = true;
    }
  });
  (await next(kernel, "may_call")).run();
  kernel.stop();
  assert.equal(await turn, "stopped");
  await kernel.allDone();
  assert.deepEqual(contents(kernel), ["work", "-", "[stopped]"]);
  assert.ok(closed);
  assert.equal((await next(kernel, "turn_over")).how, "stopped");
});

test("whoever waits when it is closed is told", async () => {
  const kernel = await Kernel.open({ storage: new MemoryStorage() });
  const waits = [kernel.put("one"), kernel.put("other"), kernel.allDone()];
  const loop = bus({ [Symbol.asyncIterator]: () => kernel[Symbol.asyncIterator]() } as Kernel, [["never"]]);
  kernel.kill();
  assert.deepEqual(await Promise.all(waits), ["suspended", "suspended", undefined]);
  assert.equal(await kernel.put("late"), "suspended");
  await loop;
  await kernel.close();
});

test("a signal takes a message back, or stops the turn that has it", async () => {
  const kernel = await Kernel.open({ choose: true });
  const [waits, runs] = [new AbortController(), new AbortController()];
  const first = kernel.put("first", { signal: runs.signal });
  const want = await next(kernel, "choose_events");
  assert.equal(want.events[0]!.tag, first);
  want.take(want.events[0]!);
  const later = kernel.put("later", { signal: waits.signal });
  assert.deepEqual(kernel.waitingEvents, [later]);
  waits.abort();
  assert.equal(await later, "dropped");
  assert.equal((await next(kernel, "ask_model")).messages.length, 1);
  runs.abort();
  assert.equal(await first, "stopped");
  assert.equal(await kernel.put("no more", { signal: AbortSignal.abort() }), "dropped");
});

test("no call begins before the disk has its row", async (t) => {
  t.mock.method(console, "warn", () => {});
  for (const refused of [[1], [2], [1, 2, 3]]) {
    const [disk, told] = [new Moody(refused), [] as Notice[]];
    const kernel = await Kernel.open({ storage: disk, on_notice: (one) => told.push(one) });
    const work = (id: string) => [[new ToolCall(id, "work")], ["Done."]];
    void bus(kernel, [...work("a"), ...work("b")], () => disk.has("work"));
    for (let i = 0; i < 2; i++) {
      let how: string | undefined;
      void kernel.put("Begin.").then((end) => (how = end));
      while (how === undefined) {
        await setImmediate();
        if (kernel.commitError !== undefined) kernel.commitAgain(); // without the pause before the next try
      }
      assert.deepEqual([how, contents(kernel).at(-2)], ["ok", true]);
    }
    assert.equal(told.filter((one) => one.type === "rows_not_committed").length, refused.length);
    await kernel.close();
  }
});

test("a disk that always refuses", async (t) => {
  t.mock.method(console, "warn", () => {});
  const disk = new Moody(Array.from({ length: 1000 }, (_, at) => at));
  let began = 0;
  const tool = () => (began++, Symbol("no content that can be kept is told by its text"));
  let kernel = await Kernel.open({ storage: disk });
  void bus(kernel, [[new ToolCall("a", "work")]], tool);
  const turn = kernel.put("Begin.");
  while (kernel.openCalls.length === 0) await setImmediate();
  for (let i = 0; i < 3; i++) {
    kernel.commitAgain();
    await setImmediate();
  }
  assert.equal(began, 0);
  kernel.stop();
  assert.equal(await turn, "stopped");
  await assert.rejects(kernel.close(), /no room/);
  const before = contents(kernel);
  // Once there is room it can be closed.
  disk.refused.clear();
  await kernel.close();
  assert.deepEqual(contents(kernel), before);
  // The name is free, and the next one goes on knowingly without the disk.
  kernel = await Kernel.open({ storage: disk, skip_commits: true });
  assert.deepEqual(contents(kernel), before);
  disk.refused = new Set(Array.from({ length: 1000 }, (_, at) => at));
  void bus(kernel, [[new ToolCall("b", "again")], ["Done."]], tool);
  assert.equal(await kernel.put("Again."), "ok");
  await kernel.allDone();
  assert.equal(began, 1);
  assert.match(String(contents(kernel).at(-2)), /Symbol/);
  assert.ok(kernel.commitError instanceof Error && !(await disk.has("again")));
  disk.refused.clear();
  await kernel.close();
  const read = await Kernel.open({ storage: disk, start: false });
  assert.deepEqual(contents(read), contents(kernel));
  await read.close();
});

test("a question outlives a word and a restart", async () => {
  const options: KernelOptions = { storage: new MemoryStorage(), rerun: (run) => run.name === "ask" };
  let kernel = await Kernel.open(options);
  void kernel.put("Paint it.");
  const ask = await next(kernel, "ask_model");
  ask.answer(new ToolCall("a", "ask", "red?"));
  ask.end();
  (await next(kernel, "may_call")).run();
  await next(kernel, "call_tool");
  const word = kernel.put("Are you there?"); // the question goes on in the background
  const again = await next(kernel, "ask_model");
  again.answer("I still wait.");
  again.end();
  assert.equal(await word, "ok");
  await setImmediate();
  kernel.kill();
  kernel = await Kernel.open(options);
  const want = await next(kernel, "call_tool");
  assert.deepEqual([want.name, want.args, want.id, kernel.inTurn], ["ask", "red?", "a", false]);
  want.done("red");
  const { messages } = await next(kernel, "ask_model");
  assert.equal(messages.at(-1)!.content, "[ask has ended] red");
  kernel.kill();
});

test("agents of one storage share a session, each under its name", async () => {
  const slow = new (class extends MemoryStorage {
    writing = 0;
    override async write(rows: KeptRow[]): Promise<void> {
      assert.equal(++this.writing, 1, "one thing after the other");
      await setImmediate();
      await super.write(rows);
      this.writing--;
    }
  })();
  const names = ["ann", "bob", "eve"];
  for (const round of [1, 2]) {
    const all = await Promise.all(names.map((name) => Kernel.open({ storage: slow, name })));
    await assert.rejects(Kernel.open({ storage: slow, name: "bob" }), /bob/);
    await Promise.all(
      all.map(async (kernel, at) => {
        void bus(kernel, [[new ToolCall("a", "look")], [`I am ${names[at]}.`]], () => `seen by ${names[at]}`);
        assert.equal(await kernel.put(`${names[at]}, ${round}`), "ok");
      }),
    );
    // One goes and comes back while the others stay.
    await all[1]!.close();
    all[1] = await Kernel.open({ storage: slow, name: "bob" });
    all.forEach((kernel, at) => {
      const line = contents(kernel);
      assert.equal(line.length, 4 * round);
      assert.deepEqual(line.slice(-4), [`${names[at]}, ${round}`, "-", `seen by ${names[at]}`, `I am ${names[at]}.`]);
    });
    await Promise.all(all.map((kernel) => kernel.close()));
  }
  const numbers = (await slow.rows()).map((row) => row.no).sort((a, b) => a - b);
  assert.deepEqual(numbers, [...numbers.keys()]);
});

test("the other questions have their answers on them", async () => {
  const kernel = await Kernel.open({ compose: true, wrap_up: true, wait: true });
  const order: string[] = [];
  const turn = kernel.put("Look.", { sender: "ann" });
  for await (const want of kernel) {
    if (want.type === "compose_messages") {
      assert.throws(() => want.write([]), Misuse);
      want.write(want.events.map((one) => `${one.sender} says: ${one.content}`));
    } else if (want.type === "ask_model" && order.length === 0) {
      order.push("fails");
      want.fail("away", { temporary: true });
    } else if (want.type === "wait_for_model") {
      order.push("waits");
      want.start(() => setImmediate());
    } else if (want.type === "ask_model") {
      order.push("answers");
      want.answer("Green.");
      want.end();
    } else if (want.type === "wrap_up_turn") {
      want.start(() => order.push(`last things, ${want.how}`));
    } else if (want.type === "turn_over") break;
  }
  assert.deepEqual(order, ["fails", "waits", "answers", "last things, ok"]);
  assert.equal(await turn, "ok");
  assert.deepEqual(contents(kernel), ["ann says: Look.", "Green."]);
});

test("the conversation is changed", async () => {
  const kernel = await Kernel.open();
  kernel.add("system", "be kind");
  await kernel.allDone();
  void bus(kernel, [["One."], ["Two."], ["Three."]]);
  await kernel.put("first");
  const left = kernel.lineNumber;
  kernel.switch([[0, 1], { role: "user", content: "in short" }], { ask_again: true });
  kernel.switch([[0, 1]], { line: left }); // too late: that line is left
  await kernel.allDone();
  assert.deepEqual(contents(kernel), ["be kind", "in short", "Two."]);
  assert.equal(await kernel.switch([[0, 1]], { content: "third" }), "ok");
  assert.deepEqual(contents(kernel), ["be kind", "third", "Three."]);
  assert.throws(() => kernel.switch([[0, 9]]), Misuse);
});

test("a call goes to the background", async () => {
  const kernel = await Kernel.open();
  const ends = later<string>();
  void bus(kernel, [[new ToolCall("a", "dig")], ["Meanwhile."], ["There it is."]], () => (kernel.toBackground(), ends.promise));
  assert.equal(await kernel.put("Dig."), "ok");
  assert.deepEqual(kernel.openCalls, [{ call: 1, id: "a", name: "dig" }]);
  ends.resolve("a pond");
  await kernel.allDone();
  assert.deepEqual(contents(kernel).slice(-2), ["[dig has ended] a pond", "There it is."]);
});

/** Whether the kernel would wait after this fault. */
async function waits(fault: unknown): Promise<boolean> {
  const kernel = await Kernel.open({ wait: true });
  void kernel.put("Look.");
  (await next(kernel, "ask_model")).start(async () => {
    throw fault;
  });
  const { value } = await kernel[Symbol.asyncIterator]().next();
  kernel.kill();
  return value.type === "wait_for_model";
}

test("which faults of a model are for now", async (t) => {
  t.mock.method(console, "warn", () => {});
  const lost = await fetch("http://127.0.0.1:1/").catch((why) => why);
  const wrapped = new Error("Connection error.", { cause: lost });
  const late = await sleep(1000, undefined, { signal: AbortSignal.timeout(1) }).catch((why) => why.cause ?? why);
  const broken = (() => {
    try {
      return (undefined as any).messages;
    } catch (why) {
      return why;
    }
  })();
  const cases: [unknown, boolean][] = [
    [lost, true],
    [wrapped, true],
    [late, true],
    [new Temporary("try again"), true],
    [new Response("", { status: 429 }), true],
    [new Response("", { status: 503 }), true],
    [Object.assign(new Error("overloaded"), { status: 529 }), true],
    [Object.assign(new Error("read"), { code: "ECONNRESET" }), true],
    [new TypeError("network error"), true],
    [new TypeError("Load failed"), true],
    [new Response("", { status: 401 }), false],
    [Object.assign(new Error("bad"), { status: 400, cause: lost }), false],
    [broken, false],
    [new Error("no"), false],
    ["a text", false],
    [undefined, false],
  ];
  for (const [fault, expected] of cases) assert.equal(await waits(fault), expected, String(fault));
});

test("a signal of a want that was asked for late is aborted too", async () => {
  const kernel = await Kernel.open();
  void kernel.put("Look.");
  const ask = await next(kernel, "ask_model");
  assert.ok(ask instanceof AskModel);
  kernel.stop();
  assert.ok(ask.signal.aborted);
  let began = false;
  ask.start((signal) => (began = signal.aborted));
  assert.ok(began);
  await kernel.allDone();
  ask.end();
  assert.equal(kernel.inTurn, false);
});

test("a storage that cannot be read does not keep the next try from opening", async () => {
  const disk: Storage & { broken: boolean } = Object.assign(new MemoryStorage(), { broken: true });
  const rows = disk.rows.bind(disk);
  disk.rows = async () => {
    if (disk.broken) throw new Error("not there");
    return rows();
  };
  await assert.rejects(Kernel.open({ storage: disk }), /not there/);
  disk.broken = false;
  await (await Kernel.open({ storage: disk })).close();
});

test("a dropped line is asked again with one option, and without it the turn says so", async (t) => {
  t.mock.method(console, "warn", () => {});
  const told: Notice[] = [];
  const kernel = await Kernel.open({ retry: { first: 1 }, on_notice: (one) => told.push(one) });
  const turn = kernel.put("Hi.");
  let tries = 0;
  for await (const want of kernel) {
    if (want.type === "turn_over") {
      assert.deepEqual(want, { type: "turn_over", how: "ok" });
      break;
    }
    if (want.type !== "ask_model") continue;
    // Half an answer is not left behind.
    assert.deepEqual([want.messages.length, want.half_answer], [1, false]);
    want.start(async function* () {
      yield "Hel";
      if (++tries < 3) throw Object.assign(new Error("socket hang up"), { code: "ECONNRESET" });
      yield "lo.";
    });
  }
  assert.deepEqual([await turn, kernel.lastAnswer], ["ok", "Hello."]);
  // The screen takes away what stood there, each time before it hears why.
  const failures = told.filter((one) => one.type === "request_failed" || one.type === "answer_taken_back");
  assert.deepEqual(failures.map((one) => (one.type === "request_failed" ? [one.why, one.again, (one.fault as { code?: string }).code] : one.request)), [
    1, ["Error: socket hang up", 1, "ECONNRESET"], 2, ["Error: socket hang up", 2, "ECONNRESET"],
  ]);

  const alone = await Kernel.open();
  const lost = new TypeError("fetch failed", { cause: new Error("connect ECONNREFUSED") });
  for (const [fault, mayPass] of [[new Temporary("too much to do"), true], [new Error("no such model"), false], [lost, true]] as const) {
    const turn = alone.put("Hi.");
    (await next(alone, "ask_model")).fail(fault);
    const over = await next(alone, "turn_over");
    assert.equal(over.how, "failed");
    assert.ok(over.why!.startsWith(String(fault)));
    assert.equal(over.fault, fault);
    assert.equal(over.why!.includes("ECONNREFUSED"), fault === lost);
    assert.equal(over.why!.includes("`retry`"), mayPass);
    assert.deepEqual([await turn, alone.lastAnswer], ["failed", undefined]);
  }
});

test("a stop says what goes on, and everything is stopped with one call", async () => {
  const storage = new MemoryStorage();
  let kernel = await Kernel.open({ storage });
  const begins = later<void>();
  let search: AbortSignal | undefined;
  const work = async (_: CallTool, signal: AbortSignal) => {
    search = signal;
    begins.resolve();
    await sleep(3_600_000, undefined, { signal });
  };
  void bus(kernel, [[new ToolCall("a", "search")], ["Yes."]], work);
  kernel.put("Look.");
  await begins.promise;
  assert.equal(await kernel.put("Are you there?"), "ok");
  const [going] = kernel.stop();
  assert.deepEqual([going!.id, going!.name], ["a", "search"]);
  kernel.stop("another");
  kernel.stop(99);
  assert.equal(search!.aborted, false);
  kernel.stopAll();
  assert.deepEqual([search!.aborted, kernel.stop()], [true, []]);
  await kernel.allDone();
  assert.equal(kernel.line.length, 5); // nobody was asked because of the end
  await kernel.close();
  kernel = await Kernel.open({ storage });
  assert.equal(kernel.inTurn, false);
  void bus(kernel, [["Here."]]);
  await kernel.put("And now?");
  const end = kernel.line.at(-3)!;
  assert.deepEqual([end.role, end.sender, end.how, end.call_id], ["user", "search", "stopped", "a"]);
  assert.equal(kernel.line.at(-2)!.sender, undefined);
  await kernel.close();
});

test("what a tool says after a stop is how far it came", async (t) => {
  const warn = t.mock.method(console, "warn", () => {});
  const far = "97 of 200 files";
  const halfway = "[stopped while it ran: it may have done some of its work]";
  const ways: [(want: CallTool) => unknown, string][] = [
    [() => far, far],
    [() => { throw new Error(far); }, `Error: ${far}`],
    [() => undefined, halfway],
    [(want) => want.stopped(), halfway],
    [(want) => { throw want.signal.reason; }, halfway],
  ];
  for (const [end, says] of ways) {
    const kernel = await Kernel.open();
    const begins = later<void>();
    void bus(kernel, [[new ToolCall("a", "search")]], async (want, signal) => {
      begins.resolve();
      await sleep(3_600_000, undefined, { signal }).catch(() => {});
      return end(want);
    });
    const turn = kernel.put("Look.");
    await begins.promise;
    kernel.stop();
    assert.equal(await turn, "stopped");
    await kernel.allDone();
    const last = kernel.line.at(-1)!;
    assert.deepEqual([last.content, last.how], [says, "stopped"]);
    kernel.kill();
  }
  assert.equal(warn.mock.callCount(), 0);
});

test("a call is stopped by whatever names it", async () => {
  for (const named of [(want: CallTool) => want, (want: CallTool) => want.id, (want: CallTool) => want.call, (_: CallTool, kernel: Kernel) => kernel.openCalls[0]!]) {
    const kernel = await Kernel.open();
    const begins = later<CallTool>();
    void bus(kernel, [[new ToolCall("a", "search")], ["Well."]], async (want, signal) => {
      begins.resolve(want);
      await sleep(3_600_000, undefined, { signal });
    });
    const turn = kernel.put("Look.");
    kernel.stop(named(await begins.promise, kernel));
    assert.deepEqual([await turn, kernel.line.at(-2)!.how], ["ok", "stopped"]);
    kernel.kill();
  }
});

test("the short way to the tools holds whatever the model writes", async () => {
  const calls: [name: string, args: Content, says: string, how: string][] = [
    ["look", { at: "the door" }, "the door is there", "ok"],
    ["lok", {}, 'there is no tool "lok"; there are: look', "error"],
    ["constructor", {}, "there is no tool", "error"],
    ["look", null, "Cannot", "error"],
  ];
  const told: Notice[] = [];
  const kernel = await Kernel.open({ on_notice: (one) => told.push(one) });
  const answers = [calls.map(([name, args], at) => new ToolCall(String(at), name, args)), ["Well."]];
  const turn = kernel.put("Look.");
  for await (const want of kernel) {
    if (want.type === "turn_over") break;
    if (want.type === "ask_model") want.start(async function* () { yield* answers.shift()!; });
    if (want.type === "may_call") want.run();
    if (want.type === "call_tool") want.start({ look: async ({ at }) => `${at} is there` });
  }
  assert.equal(await turn, "ok");
  calls.forEach(([, , says, how], at) => {
    const answer = kernel.line.find((one) => one.tool_call_id === String(at))!;
    assert.equal(answer.how, how);
    assert.ok(String(answer.content).includes(says), String(answer.content));
  });
  // Whoever runs the program hears of it, and not the model alone.
  const failed = told.filter((one) => one.type === "work_failed");
  assert.deepEqual(failed.map((one) => one.what).sort(), ["the tool constructor", "the tool lok", "the tool look"]);
  assert.ok(failed.every((one) => one.fault instanceof Error));
});

test("an adapter sees that a call failed", async (t) => {
  t.mock.method(console, "warn", () => {});
  const kernel = await Kernel.open();
  void bus(kernel, [[new ToolCall("a", "dig"), new ToolCall("b", "look")], ["Oh."]], (want) => {
    if (want.name === "dig") throw new Error("the spade is broken");
  });
  await kernel.put("Dig.");
  assert.deepEqual(kernel.line.map((one) => one.how), [undefined, undefined, "error", "ok", undefined]);
  await kernel.close();
});

/** Kernels of all languages do the same with the same dice. See courses/kernels.md. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { setImmediate } from "node:timers/promises";
import { crc32 } from "node:zlib";

import { Kernel, Misuse, ToolCall } from "../dist/index.js";
import type { KeptRow, KernelWant, Message, Notice, Storage, Turn, TurnOver } from "../dist/index.js";

const STEPS = 60;
const NAMES = ["look", "dig", "ask"];
type Open = Exclude<KernelWant, TurnOver>;

class Dice {
  state: bigint;

  constructor(seed: number) {
    this.state = BigInt(seed);
  }

  roll(sides: number): number {
    this.state = (this.state * 1103515245n + 12345n) & 0x7fffffffn;
    return Number(this.state >> 8n) % sides;
  }
}

/** It refuses some of the writes, by their number. */
class Disk implements Storage {
  readonly seed: number;
  writes = 0;
  readonly kept = new Map<number, KeptRow>();

  constructor(seed: number) {
    this.seed = seed;
  }

  async rows(): Promise<KeptRow[]> {
    return [...this.kept.values()];
  }

  async write(rows: KeptRow[]): Promise<void> {
    this.writes++;
    if ((this.writes * 7 + this.seed) % 5 === 0) throw new Error("no room");
    for (const one of rows) this.kept.set(one.no, one);
  }
}

const yes = (is: boolean) => (is ? "True" : "False");

function shown(one: Message): string {
  const said = one.blocks?.map(([, part]) => part) ?? (one.content === undefined ? [] : [one.content]);
  return `${one.role}[${said.join("|")}][${(one.calls ?? []).map((call) => call.id).join(",")}][${one.tool_call_id ?? ""}]`;
}

class Course {
  readonly dice: Dice;
  readonly trace: string[] = [];
  readonly disk: Disk | undefined;
  readonly asks: object;
  hands: Open[] = [];
  fresh: KernelWant[] = [];
  count = 0;
  names = new Map<Turn, string>();
  /** The kernel may tell of an event before `put` returns. */
  early: string | undefined;
  last: Turn | undefined;
  refused = false;
  kernel!: Kernel;
  reader!: Promise<void>;

  constructor(seed: number) {
    this.dice = new Dice(seed);
    this.disk = seed % 2 === 1 ? new Disk(seed) : undefined;
    this.asks = { choose: seed % 5 === 1, compose: seed % 7 === 2, wait: seed % 3 === 1, wrap_up: seed % 4 === 3 };
  }

  say(...words: unknown[]): void {
    this.trace.push(words.join(" "));
  }

  next(letter: string): string {
    return `${letter}${++this.count}`;
  }

  async open(): Promise<void> {
    [this.names, this.last, this.hands, this.fresh, this.refused] = [new Map(), undefined, [], [], false];
    this.kernel = await Kernel.open({ storage: this.disk, on_notice: (one) => this.notice(one), rerun: (run) => run.name === "ask", ...this.asks });
    this.reader = this.read(this.kernel, this.fresh);
  }

  async read(kernel: Kernel, fresh: KernelWant[]): Promise<void> {
    for await (const want of kernel) fresh.push(want);
  }

  /** Take in hand what has come. */
  look(): void {
    for (const want of this.fresh.splice(0)) {
      if (want.type !== "turn_over") this.hands.push(want);
      switch (want.type) {
        case "ask_model":
          this.say("ask", want.messages.length, yes(want.new_input), yes(want.half_answer), shown(want.messages.at(-1)!));
          break;
        case "may_call":
          this.say("may", want.name, want.id);
          break;
        case "call_tool":
          this.say("call", want.call, want.name, want.id);
          break;
        case "choose_events":
          this.say("choose", want.at, ...want.events.map((one) => one.content));
          break;
        case "compose_messages":
          this.say("compose", want.now_in_background.length, yes(want.busy), ...want.events.map((one) => `${one.sender}:${one.content}`));
          break;
        case "wait_for_model":
          this.say("wait");
          break;
        case "wrap_up_turn":
          this.say("wrap", want.how, ...want.background);
          break;
        case "turn_over":
          this.say("over", want.how);
      }
    }
  }

  notice(one: Notice): void {
    switch (one.type) {
      case "turn_began":
        return this.say("- began");
      case "call_waits":
        return this.say("- waits", one.call, one.behind);
      case "call_in_background":
        return this.say("- background", one.call, yes(one.still_blocks));
      case "event_settled": {
        const name = one.tag && (this.names.get(one.tag) ?? this.early);
        return name === undefined ? undefined : this.say("- settled", name, one.how);
      }
      case "line_switched":
        return this.say("- switched");
      case "rows_not_committed":
        this.say("- refused", one.up_to);
        this.refused = true;
    }
  }

  async settle(): Promise<void> {
    for (let i = 0; i < 3; i++) await setImmediate();
    this.look();
    for (const one of [...this.hands]) {
      if (one.type === "call_tool" || !one.signal.aborted) continue;
      this.leave(one);
      this.say("gone");
    }
  }

  leave(want: Open): void {
    this.hands.splice(this.hands.indexOf(want), 1);
  }

  answer(want: Open): void {
    const roll = (sides: number) => this.dice.roll(sides);
    switch (want.type) {
      case "ask_model": {
        const what = roll(6);
        if (what < 2) return want.answer(this.next("t"));
        if (what < 4) {
          const name = NAMES[roll(3)]!;
          return want.answer(new ToolCall(this.next("c"), name, "x"));
        }
        if (what === 4) want.end();
        else want.fail("away", { temporary: roll(2) === 0 });
        break;
      }
      case "may_call": {
        const what = roll(4);
        if (what === 0) want.refuse("no");
        else want.run([{}, { ordered: true }, { background: true }][what - 1]);
        break;
      }
      case "call_tool":
        if (want.signal.aborted) want.stopped();
        else if (roll(3) === 0) want.fail(this.next("f"));
        else want.done(this.next("r"));
        break;
      case "choose_events":
        want.take(...want.events.filter(() => roll(2) === 1));
        break;
      case "compose_messages": {
        const background_texts = want.now_in_background.map(() => this.next("b"));
        want.write(want.events.map((one) => `m:${one.content}`), { background_texts });
        break;
      }
      case "wait_for_model":
        want.over(roll(3) === 0 ? "gave_up" : "time");
        break;
      case "wrap_up_turn":
        want.done();
    }
    this.leave(want);
  }

  named(name: string, put: () => Turn): void {
    this.early = name;
    try {
      this.last = put();
      this.names.set(this.last, name);
    } finally {
      this.early = undefined;
    }
  }

  put(how: number): void {
    const name = this.next("u");
    const sender = this.dice.roll(3) === 0 ? "ann" : "user";
    this.named(name, () => this.kernel.put(name, { sender, ...[{}, {}, { own_turn: true }, { wakes: false }][how] }));
  }

  switch(says: boolean): void {
    const end = this.dice.roll(this.kernel.line.length + 1);
    try {
      if (!says) return this.kernel.switch([[0, end]]);
      const name = this.next("e");
      this.named(name, () => this.kernel.switch([[0, end]], { content: name }));
    } catch (fault) {
      if (!(fault instanceof Misuse)) throw fault;
      this.say("no line");
    }
  }

  async step(): Promise<void> {
    const roll = (sides: number) => this.dice.roll(sides);
    if (this.refused) {
      this.refused = false;
      return roll(2) === 0 ? this.kernel.commitAgain() : this.kernel.skipCommit();
    }
    const what = roll(20);
    if (what < 12 && this.hands.length > 0) return this.answer(this.hands[roll(this.hands.length)]!);
    const calls = this.kernel.openCalls;
    if (what === 13) this.kernel.stop();
    else if (what === 14 && calls.length > 0) this.kernel.stop(calls[roll(calls.length)]!.call);
    else if (what === 15 && calls.length > 0) this.kernel.toBackground(calls[roll(calls.length)]!.call);
    else if (what === 16 && this.last !== undefined) this.kernel.drop(this.last, { stop: roll(2) === 1 });
    else if (what === 17) this.switch(roll(2) === 1);
    else if (what === 18 && this.disk !== undefined) {
      this.kernel.kill();
      await this.reader;
      this.say("again");
      await this.open();
    } else this.put(roll(4));
  }

  async run(): Promise<[trace: string[], rows: number]> {
    await this.open();
    for (let at = 0; at < STEPS; at++) {
      await this.settle();
      this.say(`${at}.`);
      await this.step();
    }
    await this.settle();
    this.say("the end");
    for (const one of this.kernel.line) this.say(shown(one));
    this.say(...this.kernel.openCalls.map((one) => `${one.call}:${one.name}`));
    this.kernel.kill();
    await this.reader;
    const rows = [...(this.disk?.kept.values() ?? [])].filter((one) => one.no > 0).sort((a, b) => a.no - b.no);
    return [this.trace, crc32(Buffer.concat(rows.map((one) => one.bytes)))];
  }
}

test("the kernels of all languages do the same", async (t) => {
  t.mock.method(console, "warn", () => {});
  const record = readFileSync(new URL("../../courses/kernels.txt", import.meta.url), "utf-8").trimEnd().split("\n");
  const wrong: string[] = [];
  for (const line of record) {
    const seed = line.split(" ")[0]!;
    const [trace, rows] = await new Course(Number(seed)).run();
    const text = trace.join("\n");
    if (process.env.KARYO_TRACE === seed) console.log(text);
    if (line !== `${seed} ${trace.length} ${crc32(text)} ${rows}`) wrong.push(seed);
  }
  assert.deepEqual(wrong, [], "KARYO_TRACE shows one of these seeds");
  assert.ok(record.length >= 400);
});

/**
 * Karyo, the kernel of an agent.
 *
 *     const kernel = await Kernel.open();
 *     kernel.put("Hello");
 *     for await (const want of kernel) { ... }
 *
 * `load` and `Core` are the same without the loop: one step in, a list of wants out.
 */
import { pack, unpack } from "./pack.ts";
import type { Content } from "./pack.ts";
import type { Act, Input, Options, ResumePoint, Said, Start, State, Want } from "./protocol.ts";

export { pack, unpack };
export type { Content };
export { ToolCall } from "./protocol.ts";
export type { Act, CallEnd, Decision, EventKind, Input, KeptRow, Message, Options, Piece, ResumePoint, Retry, Run, Said, Start, State, TurnEnd, TurnEvent, WaitingEvent, Want } from "./protocol.ts";
export { AskModel, CallTool, ChooseEvents, ComposeMessages, Kernel, MayCall, Temporary, WaitForModel, WrapUpTurn } from "./kernel.ts";
export type { KernelOptions, KernelWant, Notice, OpenCall, PutOptions, Tools, Turn, TurnOver, WhichCall } from "./kernel.ts";
export { MemoryStorage } from "./storage.ts";
export type { Storage } from "./storage.ts";

/** The functions of karyo.h, and two for memory. A pointer is a number. */
type Functions = {
  memory: WebAssembly.Memory;
  karyo_format(): number;
  karyo_open(options: number, length: number, made: number): number;
  karyo_open_beside(one: number, options: number, length: number, made: number): number;
  karyo_start(one: number, how: number, length: number): number;
  karyo_step(one: number, inputs: number, length: number): number;
  karyo_look(one: number): number;
  karyo_out(one: number, length: number): number;
  karyo_error(one: number): number;
  karyo_error_at(one: number): number;
  karyo_free(one: number): void;
  karyo_reserve(length: number): number;
  karyo_release(bytes: number, length: number): void;
};

/** An input cannot have happened. What stood before it holds: carry out its `wants`. */
export class Misuse extends Error {
  override name = "Misuse";
  readonly wants: Want[];
  /** Which input of the step it was, counted from 0. None when it was no step. */
  readonly at: number | undefined;

  constructor(why: string, wants: Want[], at?: number) {
    super(why);
    this.wants = wants;
    this.at = at;
  }
}

/** The inputs or options are not what they should be. Nothing of them was taken in. */
export class Unreadable extends Error {
  override name = "Unreadable";
  /** The first input of the step that cannot be read. None when it is about the whole. */
  readonly at: number | undefined;

  constructor(why: string, at?: number) {
    super(why);
    this.at = at;
  }
}

/** A fault inside Karyo. The core is gone; open another from its rows. Others go on. */
export class Broken extends Error {
  override name = "Broken";
}

const MISUSE = 1;

/** One loaded kernel, which can have many cores. */
export class Karyo {
  readonly #has: Functions;
  /** A place for one pointer or length. */
  readonly #place: number;

  constructor(instance: WebAssembly.Instance) {
    this.#has = instance.exports as unknown as Functions;
    this.#place = this.#has.karyo_reserve(4);
  }

  /** The version of the format that it speaks. */
  get format(): number {
    return this.#has.karyo_format();
  }

  open(options?: Options): Core {
    return this.#made(options, (at, length) => this.#has.karyo_open(at, length, this.#place));
  }

  #made(options: Options | undefined, open: (at: number, length: number) => number): Core {
    const has = this.#has;
    const made = whole(() => this.#given(options, open));
    const one = new DataView(has.memory.buffer).getUint32(this.#place, true);
    if (made !== 0) {
      const why = this.#why(one);
      has.karyo_free(one);
      throw new Unreadable(why);
    }
    const call = <T>(work: (has: Functions, at: number, length: number) => number, given?: object): T => {
      const how = whole(() => this.#given(given, (at, length) => work(has, at, length)));
      if (how === 0) return this.#out(one) as T;
      const which = has.karyo_error_at(one);
      const at = which < 0 ? undefined : which;
      throw how === MISUSE ? new Misuse(this.#why(one), (this.#out(one) ?? []) as Want[], at) : new Unreadable(this.#why(one), at);
    };
    const beside = (options: Options) => this.#made(options, (at, length) => has.karyo_open_beside(one, at, length, this.#place));
    return new Core(one, call, this.#out(one) as unknown as ResumePoint, () => has.karyo_free(one), beside);
  }

  /** Call `work` with the packed value in the memory of the kernel. */
  #given(value: object | undefined, work: (at: number, length: number) => number): number {
    if (value === undefined) return work(0, 0);
    const bytes = pack(value as Content);
    const at = this.#has.karyo_reserve(bytes.length);
    try {
      new Uint8Array(this.#has.memory.buffer).set(bytes, at);
      return work(at, bytes.length);
    } finally {
      this.#has.karyo_release(at, bytes.length);
    }
  }

  #out(one: number): unknown {
    const at = this.#has.karyo_out(one, this.#place);
    const length = new DataView(this.#has.memory.buffer).getUint32(this.#place, true);
    return length === 0 ? undefined : unpack(new Uint8Array(this.#has.memory.buffer, at, length));
  }

  #why(one: number): string {
    const bytes = new Uint8Array(this.#has.memory.buffer);
    const at = this.#has.karyo_error(one);
    return new TextDecoder().decode(bytes.slice(at, bytes.indexOf(0, at)));
  }
}

/** WebAssembly stops where another program would catch the fault. */
function whole(work: () => number): number {
  try {
    return work();
  } catch (fault) {
    if (fault instanceof WebAssembly.RuntimeError) throw new Broken("a fault inside Karyo", { cause: fault });
    throw fault;
  }
}

type Call = <T>(work: (has: Functions, at: number, length: number) => number, given?: object) => T;

/** One agent. `resumePoint`: where it goes on. Call `free` when it is not needed any more. */
export class Core {
  readonly resumePoint: ResumePoint;
  #one: number;
  readonly #call: Call;
  readonly #release: () => void;
  readonly #beside: (options: Options) => Core;
  #broken: Broken | undefined;

  constructor(one: number, call: Call, resumePoint: ResumePoint, release: () => void, beside: (options: Options) => Core) {
    this.#one = one;
    this.#call = (work, given) => {
      try {
        return call(work, given);
      } catch (fault) {
        if (fault instanceof Broken) this.#broken = fault;
        throw fault;
      }
    };
    this.#release = release;
    this.#beside = beside;
    this.resumePoint = resumePoint;
  }

  get #mine(): number {
    if (this.#broken !== undefined) throw this.#broken;
    if (this.#one === 0) throw new Unreadable("this core was freed");
    return this.#one;
  }

  /** Go on with what was not done when the program ended. Once, before the first step. */
  start(how?: Start): Want[] {
    const one = this.#mine;
    return this.#call((has, at, length) => has.karyo_start(one, at, length), how);
  }

  /** Take in what happened, all of it in one moment. The wants are carried out in their order. */
  step(...inputs: Input[]): Want[];
  /** With the option `loop`. */
  step(...inputs: Said[]): Act[];
  step(...inputs: Said[]): Act[] {
    const one = this.#mine;
    return this.#call((has, at, length) => has.karyo_step(one, at, length), inputs);
  }

  /** Another agent in the session of this one, under a `name` of its own. `rows`: what is kept by now. */
  openBeside(options: Options): Core {
    void this.#mine;
    return this.#beside(options);
  }

  look(): State {
    const one = this.#mine;
    return this.#call((has) => has.karyo_look(one));
  }

  free(): void {
    // What broke is half changed: its memory stays taken.
    if (this.#one !== 0 && this.#broken === undefined) this.#release();
    this.#one = 0;
  }

  [Symbol.dispose](): void {
    this.free();
  }
}

/**
 * Load the kernel. `from`: its bytes, a compiled module, or where it is; without it the file
 * `karyo.wasm` beside this one.
 */
export async function load(from: BufferSource | WebAssembly.Module | URL | string = new URL("./karyo.wasm", import.meta.url)): Promise<Karyo> {
  const source = typeof from === "string" || from instanceof URL ? await fetched(new URL(from, import.meta.url)) : from;
  const module = source instanceof WebAssembly.Module ? source : await WebAssembly.compile(source);
  return new Karyo(await WebAssembly.instantiate(module));
}

async function fetched(where: URL): Promise<BufferSource> {
  if (where.protocol === "file:") {
    const files = await import("node:fs/promises");
    return new Uint8Array(await files.readFile(where));
  }
  const answer = await fetch(where);
  if (!answer.ok) throw new Error(`${where} answers ${answer.status}`);
  return answer.arrayBuffer();
}

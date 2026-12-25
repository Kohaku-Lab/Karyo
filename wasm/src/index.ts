/**
 * Karyo, the kernel of an agent.
 *
 *     const karyo = await load();
 *     const core = karyo.open();
 *     for (const want of core.step({ type: "event", content: "Hello" })) { ... }
 */
import { pack, unpack } from "./pack.ts";
import type { Content } from "./pack.ts";
import type { Input, Options, ResumePoint, Start, State, Want } from "./protocol.ts";

export { pack, unpack };
export type { Content };
export type * from "./protocol.ts";

/** The functions of karyo.h, and two for memory. A pointer is a number. */
type Functions = {
  memory: WebAssembly.Memory;
  karyo_format(): number;
  karyo_open(options: number, length: number, made: number): number;
  karyo_start(one: number, how: number, length: number): number;
  karyo_step(one: number, inputs: number, length: number): number;
  karyo_look(one: number): number;
  karyo_out(one: number, length: number): number;
  karyo_error(one: number): number;
  karyo_free(one: number): void;
  karyo_reserve(length: number): number;
  karyo_release(bytes: number, length: number): void;
};

/** An input cannot have happened. What stood before it holds: carry out its `wants`. */
export class Misuse extends Error {
  override name = "Misuse";
  readonly wants: Want[];

  constructor(why: string, wants: Want[]) {
    super(why);
    this.wants = wants;
  }
}

/** The inputs or options are not what they should be. Nothing of them was taken in. */
export class Unreadable extends Error {
  override name = "Unreadable";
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
    const has = this.#has;
    const made = this.#given(options, (at, length) => has.karyo_open(at, length, this.#place));
    const one = new DataView(has.memory.buffer).getUint32(this.#place, true);
    if (made !== 0) {
      const why = this.#why(one);
      has.karyo_free(one);
      throw new Unreadable(why);
    }
    const call = <T>(work: (has: Functions, at: number, length: number) => number, given?: object): T => {
      const how = this.#given(given, (at, length) => work(has, at, length));
      if (how === 0) return this.#out(one) as T;
      throw how === MISUSE ? new Misuse(this.#why(one), (this.#out(one) ?? []) as Want[]) : new Unreadable(this.#why(one));
    };
    return new Core(one, call, this.#out(one) as unknown as ResumePoint, () => has.karyo_free(one));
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

type Call = <T>(work: (has: Functions, at: number, length: number) => number, given?: object) => T;

/** One agent. `resumePoint`: where it goes on. Call `free` when it is not needed any more. */
export class Core {
  readonly resumePoint: ResumePoint;
  #one: number;
  readonly #call: Call;
  readonly #release: () => void;

  constructor(one: number, call: Call, resumePoint: ResumePoint, release: () => void) {
    this.#one = one;
    this.#call = call;
    this.#release = release;
    this.resumePoint = resumePoint;
  }

  get #mine(): number {
    if (this.#one === 0) throw new Unreadable("this core was freed");
    return this.#one;
  }

  /** Go on with what was not done when the program ended. Once, before the first step. */
  start(how?: Start): Want[] {
    const one = this.#mine;
    return this.#call((has, at, length) => has.karyo_start(one, at, length), how);
  }

  /** Take in what happened, all of it in one moment. The wants are carried out in their order. */
  step(...inputs: Input[]): Want[] {
    const one = this.#mine;
    return this.#call((has, at, length) => has.karyo_step(one, at, length), inputs);
  }

  look(): State {
    const one = this.#mine;
    return this.#call((has) => has.karyo_look(one));
  }

  free(): void {
    if (this.#one !== 0) this.#release();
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

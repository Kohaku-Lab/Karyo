/** Where the rows of a session are kept, and what the agents of one session share. */
import type { Core, Karyo } from "./index.ts";
import type { KeptRow, Options } from "./protocol.ts";

/** No two of these are called at the same time. */
export interface Storage {
  /** Every row that is kept, in any order. */
  rows(): Promise<KeptRow[]>;
  /** Resolves when all of them are kept, and rejects when none is. A row replaces one of the same number. */
  write(rows: KeptRow[]): Promise<void>;
  /** Somebody begins to write: until `close` no other program or page may. Rejects when one does, and says who. */
  claim?(): Promise<void>;
  /** Nobody uses it any more, until `claim` and `rows` are called again. */
  close?(): Promise<void>;
  /** It notices itself when a row was lost, and numbers may be missing for another reason. */
  readonly gaps?: boolean;
}

/** A session that lives as long as the program. */
export class MemoryStorage implements Storage {
  readonly #rows = new Map<number, KeptRow>();

  async rows(): Promise<KeptRow[]> {
    return [...this.#rows.values()];
  }

  async write(rows: KeptRow[]): Promise<void> {
    for (const one of rows) this.#rows.set(one.no, one);
  }
}

const known = new WeakMap<Storage, Shared>();

/** The agents of one storage. One thing after the other is done with it. */
export class Shared {
  readonly #storage: Storage;
  readonly #cores = new Set<Core>();
  #last: Promise<unknown> = Promise.resolve();
  /** Up to here every row is kept; -1 when there is none. */
  #kept = -1;

  static of(storage: Storage): Shared {
    let shared = known.get(storage);
    if (shared === undefined) known.set(storage, (shared = new Shared(storage)));
    return shared;
  }

  private constructor(storage: Storage) {
    this.#storage = storage;
  }

  #next<T>(work: () => Promise<T>): Promise<T> {
    const done = this.#last.then(work);
    this.#last = done.catch(() => {});
    return done;
  }

  open(karyo: Karyo, options: Options): Promise<Core> {
    return this.#next(async () => {
      const [other] = this.#cores;
      if (other === undefined) await this.#storage.claim?.();
      try {
        const rows = await this.#storage.rows();
        const whole: Options = { ...options, rows, gaps: this.#storage.gaps ?? false };
        const core = other === undefined ? karyo.open(whole) : other.openBeside(whole);
        if (other === undefined) this.#kept = rows.reduce((last, one) => Math.max(last, one.no), -1);
        this.#cores.add(core);
        return core;
      } catch (why) {
        if (other === undefined) await this.#storage.close?.();
        throw why;
      }
    });
  }

  async #write(rows: KeptRow[]): Promise<void> {
    // Another agent may have had them written meanwhile.
    const left = rows.filter((one) => one.no > this.#kept);
    if (left.length === 0) return;
    await this.#storage.write(left);
    this.#kept = left.reduce((last, one) => Math.max(last, one.no), this.#kept);
  }

  /** `told` is called before anything else is done with the storage. */
  write(rows: KeptRow[], told: (refused?: { why: unknown }) => void): Promise<void> {
    return this.#next(async () => {
      try {
        await this.#write(rows);
      } catch (why) {
        return told({ why });
      }
      told();
    });
  }

  /** Keep whatever is not kept. */
  save(core: Core): Promise<void> {
    return this.#next(async () => {
      for (const one of core.step({ type: "save" })) {
        if (one.type !== "commit_rows") continue;
        await this.#write(one.rows);
        core.step({ type: "rows_committed", up_to: one.up_to });
      }
    });
  }

  leave(core: Core): Promise<void> {
    return this.#next(async () => {
      this.#cores.delete(core);
      core.free();
      if (this.#cores.size === 0) await this.#storage.close?.();
    });
  }
}

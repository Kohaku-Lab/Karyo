/** A session in the IndexedDB of a browser, for a page or a worker. */
import type { KeptRow } from "./protocol.ts";
import type { Storage } from "./storage.ts";

const VERSION = 1;
/** So many milliseconds a page that is being closed or loaded again has to let go. */
const PATIENCE = 1000;
type Row = KeptRow & { session: string };

function done<T>(asked: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    asked.onsuccess = () => resolve(asked.result);
    asked.onerror = () => reject(asked.error);
  });
}

/**
 * The sessions of a site lie in its database `karyo`, each under its own name. One page at a
 * time writes to a session: while a kernel is open on it, that of another page is refused. A
 * browser that runs out of room may clear what a site keeps, unless the page was given
 * `navigator.storage.persist()`.
 */
export class PageStorage implements Storage {
  readonly #session: string;
  #base: IDBDatabase | undefined;
  /** The number of the last row that is there, as far as is known here. */
  #last = -1;
  /** Lets go of the session, and resolves when that has happened. */
  #free: (() => Promise<unknown>) | undefined;

  constructor(session: string) {
    this.#session = session;
  }

  /** A page that was closed lets go by itself. Where there are no locks, in a page without https, only what is written tells two pages apart. */
  async claim(): Promise<void> {
    const locks = (globalThis.navigator as Navigator | undefined)?.locks;
    if (locks === undefined || this.#free !== undefined) return;
    await new Promise<void>((resolve, reject) => {
      const signal = AbortSignal.timeout(PATIENCE);
      const over = locks.request(`karyo: ${this.#session}`, { signal }, () => {
        return new Promise<void>((free) => {
          this.#free = () => (free(), over);
          resolve();
        });
      });
      over.catch((why) => reject(signal.aborted ? new Error("another page of this site has this session open") : why));
    });
  }

  async rows(): Promise<KeptRow[]> {
    const store = (await this.#open()).transaction("rows").objectStore("rows");
    const rows: Row[] = await done(store.getAll(this.#mine));
    const last = rows.reduce((last, one) => Math.max(last, one.no), -1);
    if (this.#last >= 0 && last !== this.#last) throw taken();
    this.#last = last;
    return rows.map(({ no, name, bytes }) => ({ no, name, bytes }));
  }

  async write(rows: KeptRow[]): Promise<void> {
    if (rows.length === 0) return;
    const base = await this.#open();
    const change = base.transaction("rows", "readwrite", { durability: "strict" });
    const store = change.objectStore("rows");
    let refused: unknown;
    const written = new Promise<void>((resolve, reject) => {
      change.oncomplete = () => resolve();
      change.onabort = () => reject(refused ?? change.error ?? new Error("the browser has not kept it"));
    });
    const last = store.openKeyCursor(this.#mine, "prev");
    last.onsuccess = () => {
      const no = last.result === null ? -1 : (last.result.primaryKey as [string, number])[1];
      try {
        if (no !== this.#last) throw taken();
        for (const { no, name, bytes } of rows) store.put({ session: this.#session, no, name, bytes });
      } catch (why) {
        refused = why;
        change.abort();
      }
    };
    await written;
    this.#last = rows.reduce((last, one) => Math.max(last, one.no), this.#last);
  }

  async close(): Promise<void> {
    this.#base?.close();
    this.#base = undefined;
    this.#last = -1;
    const free = this.#free;
    this.#free = undefined;
    await free?.();
  }

  /** Forget the session. No kernel may use it then. */
  async remove(): Promise<void> {
    const store = (await this.#open()).transaction("rows", "readwrite").objectStore("rows");
    await done(store.delete(this.#mine));
    await this.close();
  }

  /** Every row of this session: a list sorts behind every number. */
  get #mine(): IDBKeyRange {
    return IDBKeyRange.bound([this.#session], [this.#session, []]);
  }

  async #open(): Promise<IDBDatabase> {
    if (this.#base !== undefined) return this.#base;
    const asked = indexedDB.open("karyo", VERSION);
    asked.onupgradeneeded = () => asked.result.createObjectStore("rows", { keyPath: ["session", "no"] });
    try {
      this.#base = await done(asked);
    } catch (why) {
      if ((why as { name?: string }).name === "VersionError") throw new Error("the sessions of this site are of a later Karyo", { cause: why });
      throw why;
    }
    const base = this.#base;
    // Another page, with a later Karyo, may go on.
    base.onversionchange = () => {
      base.close();
      if (this.#base === base) this.#base = undefined;
    };
    return base;
  }
}

function taken(): Error {
  return new Error("another page has written to this session since it was opened here; open it again");
}

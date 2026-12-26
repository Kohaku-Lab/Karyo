/** A session in one file, for Node, Deno and Bun. */
import { open } from "node:fs/promises";
import type { FileHandle } from "node:fs/promises";
import { dirname } from "node:path";

import { Claim } from "./claim.ts";
import { BEFORE, begins, HEAD, read, record } from "./file.ts";
import type { KeptRow } from "./protocol.ts";
import type { Storage } from "./storage.ts";

/**
 * A session in one file that only grows, which the storages of the same name for Rust and Python
 * read too.
 *
 * What was written is on the disk itself when `write` resolves, also when the power fails then.
 * One program at a time writes to a file: while a kernel is open on it, another one is refused and
 * hears who has it. When a program ends, also when it is killed, the file is free.
 */
export class FileStorage implements Storage {
  /** The states of plugins, which Rust and Python may keep there, are numbered with the rows. */
  readonly gaps = true;
  readonly #path: string;
  #file: FileHandle | undefined;
  /** Whether it has read what is there. */
  #isRead = false;
  /** Behind the last whole record; 0 when the file has not begun. */
  #end = 0;
  /** How long the file was when it was looked at last. */
  #size = 0;
  /** The first bytes of a record that the disk refused, and that may stand there all the same. */
  #refused: Uint8Array | undefined;
  #isLost = false;
  #claim: Claim | undefined;

  /** A file that is not there begins with the first row. */
  constructor(path: string) {
    this.#path = path;
  }

  async claim(): Promise<void> {
    await this.#says(async () => (this.#claim ??= await Claim.take(this.#path)));
  }

  /** Rejects when it is damaged, of a later Karyo or no session at all. The file stays as it is. */
  async rows(): Promise<KeptRow[]> {
    return this.#says(async () => {
      if (this.#isRead) await this.#look();
      const bytes = await this.#bytes(0);
      this.#size = bytes.length;
      if (!begins(bytes)) {
        [this.#end, this.#isRead] = [0, true];
        return [];
      }
      const { rows, end } = read(bytes.subarray(HEAD.length), HEAD.length);
      [this.#end, this.#isRead] = [end, true];
      return rows;
    });
  }

  async write(rows: KeptRow[]): Promise<void> {
    if (rows.length === 0) return;
    await this.#says(async () => {
      if (!this.#isRead) throw new Error("its rows were not read");
      await this.#look();
      const file = (this.#file ??= await open(this.#path, "a"));
      if (this.#end === 0 && this.#size > 0) {
        await this.#cut(0);
        this.#size = 0;
      }
      const isNew = this.#end === 0;
      const at = isNew ? HEAD.length : this.#size;
      const one = record(rows, at, isNew ? 0 : at - this.#end);
      const bytes = isNew ? Buffer.concat([HEAD, one]) : one;
      const expected = this.#size + bytes.length;
      // Until it is known to be on the disk.
      this.#refused = one.slice(0, BEFORE);
      try {
        await file.appendFile(bytes);
        await file.datasync();
      } catch (why) {
        // Nothing of it stays. When it does all the same, the next look finds it.
        await this.#cut(this.#size, expected).catch(() => {});
        throw why;
      }
      const { size } = await file.stat();
      if (size !== expected && Buffer.compare(await this.#bytes(at, BEFORE), this.#refused) !== 0) this.#lose();
      if (isNew) await this.#syncFolder();
      this.#refused = undefined;
      [this.#size, this.#end] = [size, at + one.length];
    });
  }

  async close(): Promise<void> {
    await this.#file?.close();
    this.#file = this.#refused = undefined;
    [this.#isRead, this.#isLost, this.#end, this.#size] = [false, false, 0, 0];
    const claim = this.#claim;
    this.#claim = undefined;
    await claim?.free();
  }

  /** Whether the file is as it was left. */
  async #look(): Promise<void> {
    if (this.#isLost) this.#lose();
    const length = this.#file === undefined ? await this.#length() : (await this.#file.stat()).size;
    if (length === this.#size && this.#refused === undefined) return;
    if (length < this.#end) this.#lose();
    const bytes = await this.#bytes(this.#end);
    const size = this.#end + bytes.length;
    const isNew = this.#end === 0;
    if (isNew && !begins(bytes)) {
      this.#size = size;
      return;
    }
    const base = isNew ? HEAD.length : this.#end;
    const { count, end } = read(isNew ? bytes.subarray(HEAD.length) : bytes, base);
    // What the disk refused here may be there: then it counts, and comes once more.
    const at = Math.max(this.#size, HEAD.length);
    const isOwn = count === 1 && this.#refused !== undefined && Buffer.compare(await this.#bytes(at, BEFORE), this.#refused) === 0;
    if (count > 0 && !isOwn) this.#lose();
    [this.#size, this.#end] = [size, end];
  }

  #lose(): never {
    this.#isLost = true;
    throw new Error("another program has written to it since it was opened here; open it again");
  }

  async #with<T>(flags: string, work: (file: FileHandle) => Promise<T>): Promise<T> {
    const file = await open(this.#path, flags);
    try {
      return await work(file);
    } finally {
      await file.close();
    }
  }

  async #length(): Promise<number> {
    return this.#with("r", async (file) => (await file.stat()).size).catch(nothingThere(0));
  }

  /** What stands there from this place on. A file that is not there is empty. */
  async #bytes(from: number, length?: number): Promise<Uint8Array> {
    return this.#with("r", async (file) => {
      const bytes = Buffer.alloc(length ?? Math.max(0, (await file.stat()).size - from));
      let count = 0;
      while (count < bytes.length) {
        const { bytesRead } = await file.read(bytes, count, bytes.length - count, from + count);
        if (bytesRead === 0) break;
        count += bytesRead;
      }
      return bytes.subarray(0, count);
    }).catch(nothingThere(new Uint8Array()));
  }

  /** A file that is open to append cannot be cut on every system. */
  async #cut(size: number, longest = Infinity): Promise<void> {
    await this.#with("r+", async (file) => {
      if ((await file.stat()).size <= longest) await file.truncate(size);
    });
  }

  /** That the file is there at all is written into its folder. */
  async #syncFolder(): Promise<void> {
    if (process.platform === "win32") return;
    const folder = await open(dirname(this.#path), "r");
    try {
      await folder.sync();
    } finally {
      await folder.close();
    }
  }

  async #says<T>(work: () => Promise<T>): Promise<T> {
    try {
      return await work();
    } catch (why) {
      throw new Error(`${this.#path}: ${why instanceof Error ? why.message : why}`, { cause: why });
    }
  }
}

function nothingThere<T>(instead: T): (why: unknown) => T {
  return (why) => {
    if ((why as { code?: string }).code === "ENOENT") return instead;
    throw why;
  };
}

/**
 * Who writes to a session: the holder of a file beside it, `<session>.lock`. The system lets go of
 * it when the program ends, however that ends. Rust and Python hold the same file.
 */
import { spawn } from "node:child_process";
import { constants, open, readFile, stat, unlink, writeFile } from "node:fs/promises";
import type { FileHandle } from "node:fs/promises";
import { basename } from "node:path";

const IS_WINDOWS = process.platform === "win32";
/** `UV_FS_O_EXLOCK`, with which Windows lets nobody else open the file. */
const ALONE_ON_WINDOWS = 0x1000_0000;
/** `O_EXLOCK`, which macOS and the BSDs have: the file is open and locked, or not open. */
const LOCKED_ON_BSD = 0x20;
const FLAGS = constants.O_RDWR | constants.O_CREAT;

/** What is held: a file of `node:fs`, or one of Deno, which has a call for the lock. */
type Held = Pick<FileHandle, "truncate" | "close"> & { write(text: string, at: number): Promise<unknown> };
type DenoFile = {
  tryLock(exclusive: boolean): Promise<boolean>;
  stat(): Promise<{ ino: number | null; dev: number }>;
  truncate(length: number): Promise<void>;
  write(bytes: Uint8Array): Promise<number>;
  close(): void;
};
const { Deno: deno } = globalThis as { Deno?: { open(path: string, how: { read: true; write: true; create: true }): Promise<DenoFile> } };

export class Claim {
  readonly #path: string;
  readonly #held: Held;

  private constructor(path: string, held: Held) {
    this.#path = path;
    this.#held = held;
  }

  /** Rejects when somebody has it, and says who. Undefined where it cannot be had: then only what is written tells two programs apart. */
  static async take(session: string): Promise<Claim | undefined> {
    const path = `${session}.lock`;
    let held: Held | "taken" = "taken";
    // A kernel that was killed here just now lets go in a moment, and so does whoever only looks
    // at a new file, such as a scanner for viruses.
    for (let tries = 1; tries <= 10 && held === "taken"; tries++) {
      if (tries > 1) await new Promise((resolve) => setTimeout(resolve, 20));
      try {
        held = await (deno !== undefined ? inDeno(path) : IS_WINDOWS ? onWindows(path) : elsewhere(path));
      } catch {
        return undefined;
      }
    }
    if (held === "taken") throw new Error(await who(path));
    // For people: nothing depends on it. Windows lets nobody read the file itself.
    const me = `${process.pid} ${basename(process.argv[1] ?? process.execPath)}\n`;
    await (IS_WINDOWS ? writeFile(`${path}:who`, me) : held.truncate(0).then(() => (held as Held).write(me, 0))).catch(() => {});
    return new Claim(path, held);
  }

  async free(): Promise<void> {
    // Who takes it meanwhile keeps it: on Windows it cannot be removed then, elsewhere it is held until it is gone.
    if (IS_WINDOWS) await this.#held.close();
    await unlink(this.#path).catch(() => {});
    if (!IS_WINDOWS) await this.#held.close();
  }
}

async function inDeno(path: string): Promise<Held | "taken"> {
  for (;;) {
    let file: DenoFile;
    try {
      file = await deno!.open(path, { read: true, write: true, create: true });
    } catch (why) {
      // Windows: Node, Rust and Python have it open alone.
      if (IS_WINDOWS && (await stat(path).catch(() => undefined)) !== undefined) return "taken";
      throw why;
    }
    if (!(await file.tryLock(true))) {
      file.close();
      return "taken";
    }
    const [mine, there] = await Promise.all([file.stat(), stat(path).catch(() => undefined)]);
    if (IS_WINDOWS || (mine.ino === there?.ino && mine.dev === there?.dev)) {
      return { truncate: (length = 0) => file.truncate(length), write: (text) => file.write(new TextEncoder().encode(text)), close: async () => file.close() };
    }
    file.close();
  }
}

async function onWindows(path: string): Promise<FileHandle | "taken"> {
  let held: FileHandle;
  try {
    held = await open(path, FLAGS | ALONE_ON_WINDOWS);
  } catch (why) {
    if ((why as { code?: string }).code === "EBUSY") return "taken";
    throw why;
  }
  if (!(await isOpenTo(path))) return held;
  await held.close();
  throw new Error("this program opens no file alone");
}

async function isOpenTo(path: string): Promise<boolean> {
  try {
    await (await open(path, "r")).close();
    return true;
  } catch {
    return false;
  }
}

async function elsewhere(path: string): Promise<FileHandle | "taken"> {
  for (;;) {
    let held: FileHandle;
    if (process.platform === "linux") {
      held = await open(path, FLAGS);
      const isMine = await locks(held.fd).catch(async (why) => {
        await held.close();
        throw why;
      });
      if (!isMine) {
        await held.close();
        return "taken";
      }
    } else {
      try {
        held = await open(path, FLAGS | LOCKED_ON_BSD | constants.O_NONBLOCK);
      } catch (why) {
        if (["EAGAIN", "EWOULDBLOCK"].includes((why as { code?: string }).code ?? "")) return "taken";
        throw why;
      }
    }
    // The one before may have removed it before it was locked here.
    const [mine, there] = await Promise.all([held.stat(), stat(path).catch(() => undefined)]);
    if (mine.ino === there?.ino && mine.dev === there.dev) return held;
    await held.close();
  }
}

/** Node has no call for it. The lock belongs to the open file, so it stays when the program `flock`, which every Linux has, is done. */
function locks(fd: number): Promise<boolean> {
  return new Promise((resolve, reject) => {
    const child = spawn("flock", ["-n", "-x", "3"], { stdio: ["ignore", "ignore", "ignore", fd] });
    child.on("error", reject);
    child.on("exit", (code) => (code === 0 || code === 1 ? resolve(code === 0) : reject(new Error(`flock ends with ${code}`))));
  });
}

async function who(path: string): Promise<string> {
  const text = await readFile(path, "utf8").catch(() => readFile(`${path}:who`, "utf8").catch(() => ""));
  const [, number, name] = /^(\d+) (.*)/.exec(text) ?? [];
  if (number === undefined) return "another program has it open, and one at a time writes to it";
  if (Number(number) === process.pid) return "this program has it open already: give the same storage to both kernels, or close the other one first";
  return `process ${number} (${name}) has it open, and one program at a time writes to it`;
}

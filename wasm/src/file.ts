/** The bytes of a session in one file, as https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md has them. */
import { pack, unpack } from "./pack.ts";
import type { Content } from "./pack.ts";
import type { KeptRow } from "./protocol.ts";

/** The name of the format, and its version. */
export const HEAD: Uint8Array = Uint8Array.of(0x6b, 0x61, 0x72, 0x79, 0x6f, 0, 1, 0);
/** Bytes before those of a batch. */
export const BEFORE = 24;
const NAME = 6;
const WIDE = 2 ** 32;

const TABLE = Uint32Array.from({ length: 256 }, (_, at) => {
  let sum = at;
  for (let bit = 0; bit < 8; bit++) sum = (sum >>> 1) ^ (sum & 1 ? 0xedb88320 : 0);
  return sum;
});

/** The CRC-32 of zip and png. */
export function crc32(bytes: Uint8Array): number {
  let sum = ~0;
  for (let at = 0; at < bytes.length; at++) sum = (sum >>> 8) ^ TABLE[(sum ^ bytes[at]!) & 0xff]!;
  return ~sum >>> 0;
}

export function viewOf(bytes: Uint8Array): DataView {
  return new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
}

/** Whether rows follow, or nothing is there yet. Throws when it is something else. */
export function begins(bytes: Uint8Array): boolean {
  let same = 0;
  while (same < HEAD.length && bytes[same] === HEAD[same]) same++;
  if (same === HEAD.length) return true;
  if (bytes.subarray(same).every((byte) => byte === 0)) return false;
  if (bytes.length >= HEAD.length && same >= NAME) throw new Error(`it is of a later Karyo, in version ${viewOf(bytes).getUint16(NAME, true)} of the format`);
  throw new Error("this is no session of Karyo");
}

/** The record of these rows that is to stand at `at`, behind `gap` bytes that are of none. */
export function record(rows: KeptRow[], at: number, gap: number): Uint8Array {
  // Row 0 is the state `format` of the session itself.
  const batch = pack(rows.map(({ no, name, bytes }) => (no === 0 ? ["", "format", bytes] : [no, name, bytes])));
  if (batch.length >= WIDE || gap >= WIDE) throw new Error("more than 4 GB at once");
  const all = new Uint8Array(BEFORE + batch.length);
  const view = viewOf(all);
  all.set(batch, BEFORE);
  view.setUint32(0, batch.length, true);
  view.setUint32(4, gap, true);
  view.setUint32(8, at % WIDE, true);
  view.setUint32(12, Math.floor(at / WIDE), true);
  view.setUint32(16, crc32(batch), true);
  view.setUint32(20, crc32(all.subarray(0, 20)), true);
  return all;
}

/**
 * The rows in `bytes`, which stand at `base` of a file behind its last whole record, how many
 * records those are, and where the last of them ends. What follows was never whole. States of
 * plugins, which only Rust and Python have, are passed over.
 */
export function read(bytes: Uint8Array, base: number): { rows: KeptRow[]; count: number; end: number } {
  const view = viewOf(bytes);
  const rows: KeptRow[] = [];
  let [end, count, at] = [0, 0, 0];
  while (at + BEFORE <= bytes.length) {
    const place = base + at;
    const length = view.getUint32(at, true);
    const isWhole =
      view.getUint32(at + 8, true) === place % WIDE &&
      view.getUint32(at + 12, true) === Math.floor(place / WIDE) &&
      view.getUint32(at + 20, true) === crc32(bytes.subarray(at, at + 20)) &&
      at + BEFORE + length <= bytes.length &&
      view.getUint32(at + 16, true) === crc32(bytes.subarray(at + BEFORE, at + BEFORE + length));
    if (!isWhole) {
      at++;
      continue;
    }
    if (view.getUint32(at + 4, true) !== at - end) throw damaged(base + end);
    for (const item of batchOf(bytes.subarray(at + BEFORE, at + BEFORE + length), place)) {
      const [first, second, row] = item;
      if (typeof first === "number") rows.push({ no: first, name: second, bytes: row });
      else if (first === "" && second === "format") rows.push({ no: 0, name: "", bytes: row });
    }
    at += BEFORE + length;
    end = at;
    count++;
  }
  return { rows, count, end: base + end };
}

function batchOf(bytes: Uint8Array, place: number): [number | string, string, Uint8Array][] {
  let batch: Content;
  try {
    batch = unpack(bytes);
  } catch {
    throw damaged(place);
  }
  const isItem = (one: Content) => Array.isArray(one) && one.length === 3 && ["number", "string"].includes(typeof one[0]) && typeof one[1] === "string" && one[2] instanceof Uint8Array;
  if (!Array.isArray(batch) || !batch.every(isItem)) throw damaged(place);
  return batch as [number | string, string, Uint8Array][];
}

function damaged(at: number): Error {
  return new Error(`it is damaged at byte ${at}: what stands there was whole`);
}

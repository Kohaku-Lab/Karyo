import {
  appendFileSync,
  existsSync,
  readFileSync,
  truncateSync,
} from "node:fs";
import type { KeptRow } from "@kohaku-lab/karyo";

type Line = [no: number, name: string, bytes: string][];

/** The rows of a session in a file. Each line is one batch, and a line that is not whole does not count. */
export function kept(file: string): KeptRow[] {
  if (!existsSync(file)) return [];
  const text = readFileSync(file);
  const whole = text.subarray(0, text.lastIndexOf("\n") + 1);
  truncateSync(file, whole.length);
  const lines: Line[] = whole
    .toString()
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line));
  return lines.flat().map(([no, name, bytes]) => ({
    no,
    name,
    bytes: new Uint8Array(Buffer.from(bytes, "base64")),
  }));
}

/** Puts a batch behind them. It is on disk when this returns. */
export function keep(file: string, rows: KeptRow[]) {
  const line: Line = rows.map(({ no, name, bytes }) => [
    no,
    name,
    Buffer.from(bytes).toString("base64"),
  ]);
  appendFileSync(file, `${JSON.stringify(line)}\n`, { flush: true });
}

/**
 * MessagePack as https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md has it: no extension types, the shortest form of every number.
 *
 * A number of JavaScript without a fraction is packed as a whole number. Whole numbers beyond
 * 2**53 are bigints. A field that is undefined is left out.
 */

/** What a message, a call or a result says: anything that can be packed. */
export type Content = null | boolean | number | bigint | string | Uint8Array | readonly Content[] | { readonly [name: string]: Content | undefined };

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });

class Packer {
  bytes = new Uint8Array(256);
  view = new DataView(this.bytes.buffer);
  length = 0;

  /** The place of `count` new bytes. */
  room(count: number): number {
    const at = this.length;
    this.length += count;
    if (this.length > this.bytes.length) {
      const more = new Uint8Array(this.length * 2);
      more.set(this.bytes);
      this.bytes = more;
      this.view = new DataView(more.buffer);
    }
    return at;
  }

  /** A mark, and a number behind it in 0, 1, 2 or 4 bytes. */
  mark(mark: number, size: 0 | 1 | 2 | 4 = 0, value = 0): void {
    const at = this.room(1 + size);
    this.bytes[at] = mark;
    if (size === 1) this.view.setUint8(at + 1, value);
    else if (size === 2) this.view.setUint16(at + 1, value);
    else if (size === 4) this.view.setUint32(at + 1, value);
  }

  /** `one`: the mark for a length of one byte, when there is one. `two`: that for two. */
  head(length: number, tiny: number, below: number, one: number, two: number): void {
    if (length < below) this.mark(tiny + length);
    else if (one && length < 0x100) this.mark(one, 1, length);
    else if (length < 0x10000) this.mark(two, 2, length);
    else this.mark(two + 1, 4, length);
  }

  whole(value: number): void {
    if (value >= 0x80 && value < 0x100) this.mark(0xcc, 1, value);
    else if (value >= -0x20 && value < 0x80) this.mark(value & 0xff);
    else if (value >= 0x100 && value < 0x10000) this.mark(0xcd, 2, value);
    else if (value >= 0x10000 && value < 0x100000000) this.mark(0xce, 4, value);
    else if (value < 0 && value >= -0x80) this.mark(0xd0, 1, value);
    else if (value < 0 && value >= -0x8000) this.mark(0xd1, 2, value);
    else if (value < 0 && value >= -0x80000000) this.mark(0xd2, 4, value);
    else this.large(BigInt(value));
  }

  large(value: bigint): void {
    if (value >= -(2n ** 31n) && value < 2n ** 32n) return this.whole(Number(value));
    if (value >= 2n ** 64n || value < -(2n ** 63n)) throw new RangeError(`${value} is too large`);
    const at = this.room(9);
    this.bytes[at] = value >= 0n ? 0xcf : 0xd3;
    this.view.setBigUint64(at + 1, BigInt.asUintN(64, value));
  }

  add(bytes: Uint8Array): void {
    const at = this.room(bytes.length);
    this.bytes.set(bytes, at);
  }

  value(one: Content): void {
    if (one === null) this.mark(0xc0);
    else if (typeof one === "boolean") this.mark(one ? 0xc3 : 0xc2);
    else if (typeof one === "number") {
      if (Number.isSafeInteger(one)) this.whole(one);
      else {
        const at = this.room(9);
        this.bytes[at] = 0xcb;
        this.view.setFloat64(at + 1, one);
      }
    } else if (typeof one === "bigint") this.large(one);
    else if (typeof one === "string") {
      const said = encoder.encode(one);
      this.head(said.length, 0xa0, 32, 0xd9, 0xda);
      this.add(said);
    } else if (one instanceof Uint8Array) {
      this.head(one.length, 0, 0, 0xc4, 0xc5);
      this.add(one);
    } else if (isList(one)) {
      this.head(one.length, 0x90, 16, 0, 0xdc);
      for (const item of one) this.value(item);
    } else if (typeof one === "object") {
      const fields = Object.entries(one).filter(([, value]) => value !== undefined);
      this.head(fields.length, 0x80, 16, 0, 0xde);
      for (const [name, value] of fields) {
        this.value(name);
        this.value(value as Content);
      }
    } else throw new TypeError(`a ${typeof one} cannot be packed`);
  }
}

function isList(one: Content): one is readonly Content[] {
  return Array.isArray(one);
}

export function pack(value: Content): Uint8Array {
  const to = new Packer();
  to.value(value);
  return to.bytes.subarray(0, to.length);
}

class Reader {
  readonly bytes: Uint8Array;
  readonly view: DataView;
  at = 0;

  constructor(bytes: Uint8Array) {
    this.bytes = bytes;
    this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }

  take(count: number): number {
    const at = this.at;
    this.at += count;
    if (this.at > this.bytes.length) throw new RangeError("the bytes end too early");
    return at;
  }

  /** A number of 1, 2 or 4 bytes. */
  length(step: number): number {
    const at = this.take(1 << step);
    if (step === 0) return this.view.getUint8(at);
    return step === 1 ? this.view.getUint16(at) : this.view.getUint32(at);
  }

  value(): Content {
    const mark = this.view.getUint8(this.take(1));
    if (mark < 0x80) return mark;
    if (mark < 0x90) return this.map(mark & 15);
    if (mark < 0xa0) return this.list(mark & 15);
    if (mark < 0xc0) return this.text(mark & 31);
    if (mark >= 0xe0) return mark - 0x100;
    switch (mark) {
      case 0xc0:
        return null;
      case 0xc2:
      case 0xc3:
        return mark === 0xc3;
      case 0xc4:
      case 0xc5:
      case 0xc6: {
        const count = this.length(mark - 0xc4);
        const at = this.take(count);
        return this.bytes.slice(at, at + count);
      }
      case 0xca:
        return this.view.getFloat32(this.take(4));
      case 0xcb:
        return this.view.getFloat64(this.take(8));
      case 0xcc:
      case 0xcd:
      case 0xce:
        return this.length(mark - 0xcc);
      case 0xcf:
        return small(this.view.getBigUint64(this.take(8)));
      case 0xd0:
        return this.view.getInt8(this.take(1));
      case 0xd1:
        return this.view.getInt16(this.take(2));
      case 0xd2:
        return this.view.getInt32(this.take(4));
      case 0xd3:
        return small(this.view.getBigInt64(this.take(8)));
      case 0xd9:
      case 0xda:
      case 0xdb:
        return this.text(this.length(mark - 0xd9));
      case 0xdc:
      case 0xdd:
        return this.list(this.length(mark - 0xdb));
      case 0xde:
      case 0xdf:
        return this.map(this.length(mark - 0xdd));
      default:
        throw new RangeError(`the mark ${mark} is of a kind that the format does not use`);
    }
  }

  text(count: number): string {
    const at = this.take(count);
    return decoder.decode(this.bytes.subarray(at, at + count));
  }

  list(count: number): Content[] {
    const all: Content[] = [];
    for (let i = 0; i < count; i++) all.push(this.value());
    return all;
  }

  map(count: number): { [name: string]: Content } {
    const pairs: [string, Content][] = [];
    for (let i = 0; i < count; i++) pairs.push([String(this.value()), this.value()]);
    // A field may have any name, `__proto__` too.
    return Object.fromEntries(pairs);
  }
}

function small(value: bigint): number | bigint {
  const number = Number(value);
  return Number.isSafeInteger(number) ? number : value;
}

export function unpack(bytes: Uint8Array): Content {
  const from = new Reader(bytes);
  const value = from.value();
  if (from.at !== bytes.length) throw new RangeError("something stands behind the value");
  return value;
}

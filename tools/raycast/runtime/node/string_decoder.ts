// `node:string_decoder`: text from bytes that arrive in pieces.

/** How many of `bytes` form whole characters; the rest wait for the next piece. */
function whole(bytes: any, encoding: string): number {
  const n = bytes.length;
  if (encoding === "base64") return n - (n % 3);
  if (encoding === "utf16le") return n - (n % 2);
  if (encoding !== "utf8") return n;
  // Back to the last lead byte, which says how long its character is.
  for (let back = 1; back <= 3 && back <= n; back++) {
    const b = bytes[n - back];
    if (b < 0x80) return n;
    if (b >= 0xc0) return back < (b >= 0xf0 ? 4 : b >= 0xe0 ? 3 : 2) ? n - back : n;
  }
  return n;
}

const NAMES: Record<string, string> = { "utf-8": "utf8", binary: "latin1", ucs2: "utf16le", "ucs-2": "utf16le", "utf-16le": "utf16le" };

export class StringDecoder {
  encoding: string;
  rest: any = Buffer.from([]);
  constructor(encoding?: string) {
    const name = String(encoding || "utf8").toLowerCase();
    this.encoding = NAMES[name] || name;
  }
  write(piece: any): string {
    if (typeof piece === "string") return piece;
    const bytes = Buffer.concat([this.rest, Buffer.from(piece)]);
    const n = whole(bytes, this.encoding);
    this.rest = bytes.slice(n);
    return bytes.slice(0, n).toString(this.encoding as any);
  }
  end(piece?: any): string {
    const text = piece === undefined ? "" : this.write(piece);
    const left = this.rest;
    this.rest = Buffer.from([]);
    return left.length ? text + left.toString(this.encoding as any) : text;
  }
}
export default { StringDecoder };

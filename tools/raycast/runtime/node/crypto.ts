// `node:crypto`: random values, and the hashes extensions build cache keys and signatures with.
const web: any = crypto;
export const randomUUID = (): string => web.randomUUID();
export const getRandomValues = (into: any): any => web.getRandomValues(into);
export const randomBytes = (n: number): any => Buffer.from(web.getRandomValues(new Uint8Array(n)));
export const randomInt = (a: number, b?: number): number => {
  const low = b === undefined ? 0 : a, high = b === undefined ? a : b;
  return low + Math.floor((web.getRandomValues(new Uint32Array(1))[0] / 4294967296) * (high - low));
};
export const webcrypto = web;

const rol = (x: number, n: number): number => (x << n) | (x >>> (32 - n));
const ror = (x: number, n: number): number => (x >>> n) | (x << (32 - n));

/** The message with its padding and length, as 32-bit words. */
function blocks(bytes: number[], bigEndian: boolean): number[] {
  const all = bytes.concat([0x80]);
  while (all.length % 64 !== 56) all.push(0);
  const high = Math.floor(bytes.length / 0x20000000), low = (bytes.length << 3) >>> 0;
  const out: number[] = [];
  for (let i = 0; i < all.length; i += 4) {
    const [a, b, c, d] = bigEndian ? [all[i], all[i + 1], all[i + 2], all[i + 3]] : [all[i + 3], all[i + 2], all[i + 1], all[i]];
    out.push((a << 24) | (b << 16) | (c << 8) | d);
  }
  return out.concat(bigEndian ? [high, low | 0] : [low | 0, high]);
}
function bytesOf(words: number[], bigEndian: boolean): number[] {
  const out: number[] = [];
  for (const w of words) for (const n of bigEndian ? [24, 16, 8, 0] : [0, 8, 16, 24]) out.push((w >>> n) & 255);
  return out;
}

function sha1(bytes: number[]): number[] {
  const m = blocks(bytes, true), h = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
  for (let at = 0; at < m.length; at += 16) {
    const w = m.slice(at, at + 16);
    for (let i = 16; i < 80; i++) w.push(rol(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1));
    let [a, b, c, d, e] = h;
    for (let i = 0; i < 80; i++) {
      const [f, k] = i < 20 ? [(b & c) | (~b & d), 0x5a827999] : i < 40 ? [b ^ c ^ d, 0x6ed9eba1] : i < 60 ? [(b & c) | (b & d) | (c & d), 0x8f1bbcdc] : [b ^ c ^ d, 0xca62c1d6];
      const next = (rol(a, 5) + f + e + k + w[i]) | 0;
      e = d; d = c; c = rol(b, 30); b = a; a = next;
    }
    [a, b, c, d, e].forEach((v, i) => { h[i] = (h[i] + v) | 0; });
  }
  return bytesOf(h, true);
}

/** The first bits of the fractional parts of the first primes' roots: SHA-256's constants. */
function roots(count: number, power: number): number[] {
  const out: number[] = [];
  for (let n = 2; out.length < count; n++) {
    let prime = true;
    for (let i = 2; i * i <= n; i++) if (n % i === 0) prime = false;
    if (prime) { const r = Math.pow(n, power); out.push(((r - Math.floor(r)) * 4294967296) | 0); }
  }
  return out;
}
function sha256(bytes: number[]): number[] {
  const m = blocks(bytes, true), h = roots(8, 1 / 2), k = roots(64, 1 / 3);
  for (let at = 0; at < m.length; at += 16) {
    const w = m.slice(at, at + 16);
    for (let i = 16; i < 64; i++) {
      const x = w[i - 15], y = w[i - 2];
      w.push((w[i - 16] + (ror(x, 7) ^ ror(x, 18) ^ (x >>> 3)) + w[i - 7] + (ror(y, 17) ^ ror(y, 19) ^ (y >>> 10))) | 0);
    }
    const v = h.slice();
    for (let i = 0; i < 64; i++) {
      const [a, b, c, , e, f, g, last] = v;
      const one = (last + (ror(e, 6) ^ ror(e, 11) ^ ror(e, 25)) + ((e & f) ^ (~e & g)) + k[i] + w[i]) | 0;
      const two = ((ror(a, 2) ^ ror(a, 13) ^ ror(a, 22)) + ((a & b) ^ (a & c) ^ (b & c))) | 0;
      v.pop();
      v[3] = (v[3] + one) | 0;
      v.unshift((one + two) | 0);
    }
    v.forEach((x, i) => { h[i] = (h[i] + x) | 0; });
  }
  return bytesOf(h, true);
}

const TURNS = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
function md5(bytes: number[]): number[] {
  const m = blocks(bytes, false), h = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
  for (let at = 0; at < m.length; at += 16) {
    let [a, b, c, d] = h;
    for (let i = 0; i < 64; i++) {
      const round = i >> 4;
      const f = round === 0 ? (b & c) | (~b & d) : round === 1 ? (d & b) | (~d & c) : round === 2 ? b ^ c ^ d : c ^ (b | ~d);
      const g = [i, 5 * i + 1, 3 * i + 5, 7 * i][round] % 16;
      const sum = (a + f + (Math.floor(Math.abs(Math.sin(i + 1)) * 4294967296) | 0) + m[at + g]) | 0;
      a = d; d = c; c = b; b = (b + rol(sum, TURNS[round][i % 4])) | 0;
    }
    [a, b, c, d].forEach((v, i) => { h[i] = (h[i] + v) | 0; });
  }
  return bytesOf(h, false);
}

const HASHES: Record<string, (bytes: number[]) => number[]> = { sha1, sha256, md5 };
const bytesFrom = (data: any, encoding?: string): number[] => Array.from(typeof data === "string" ? (Buffer as any).from(data, encoding || "utf8") : data) as number[];

class Digest {
  parts: number[] = [];
  finish: (bytes: number[]) => number[];
  constructor(finish: (bytes: number[]) => number[]) { this.finish = finish; }
  update(data: any, encoding?: string): this { this.parts = this.parts.concat(bytesFrom(data, encoding)); return this; }
  digest(encoding?: string): any {
    const out = (Buffer as any).from(this.finish(this.parts));
    return encoding ? out.toString(encoding) : out;
  }
}
function hashOf(name: string): (bytes: number[]) => number[] {
  const hash = HASHES[name.toLowerCase().replace("-", "")];
  if (!hash) throw new Error(`crypto: ${name} isn't available in Blood Type (md5, sha1 and sha256 are)`);
  return hash;
}
export function createHash(name: string): Digest { return new Digest(hashOf(name)); }
export function createHmac(name: string, secret: any): Digest {
  const hash = hashOf(name);
  let key = bytesFrom(secret);
  if (key.length > 64) key = hash(key);
  while (key.length < 64) key.push(0);
  return new Digest((bytes) => hash(key.map((b) => b ^ 0x5c).concat(hash(key.map((b) => b ^ 0x36).concat(bytes)))));
}
export default { randomUUID, getRandomValues, randomBytes, randomInt, webcrypto, createHash, createHmac };

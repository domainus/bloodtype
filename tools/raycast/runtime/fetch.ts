// `fetch` over Blood Type's Http service, which has text bodies and no streams.
import { call } from "./host";
import { answered, linearKey } from "./exchanges";

declare const Headers: any, URLSearchParams: any, Buffer: any;
const NativeHeaders = Headers;
export { NativeHeaders as Headers };
export { exchanges } from "./exchanges";

function plainHeaders(given: any): Record<string, string> {
  const out: Record<string, string> = {};
  if (!given) return out;
  if (Array.isArray(given)) for (const [k, v] of given) out[k] = String(v);
  else if (typeof given.forEach === "function") given.forEach((v: any, k: string) => { out[k] = String(v); });
  else for (const k of Object.keys(given)) if (given[k] !== undefined) out[k] = String(given[k]);
  return out;
}

export class Response {
  status: number;
  statusText = "";
  url: string;
  headers: any;
  text_: string;
  bodyUsed = false;
  constructor(body?: string | null, init?: { status?: number; headers?: any; url?: string }) {
    this.text_ = body || "";
    this.status = (init && init.status) || 200;
    this.url = (init && init.url) || "";
    this.headers = new NativeHeaders(plainHeaders(init && init.headers));
  }
  get ok(): boolean { return this.status >= 200 && this.status < 300; }
  async text(): Promise<string> { this.bodyUsed = true; return this.text_; }
  async json(): Promise<any> { this.bodyUsed = true; return JSON.parse(this.text_); }
  async arrayBuffer(): Promise<any> { throw new Error("Blood Type's Http service answers text, so binary responses aren't available."); }
  async blob(): Promise<any> { return this.arrayBuffer(); }
  clone(): Response { return new Response(this.text_, { status: this.status, headers: this.headers, url: this.url }); }
}

export async function fetch(input: any, init?: any): Promise<Response> {
  const from = typeof input === "string" || (input && input.href) ? null : input;
  const url = from ? String(from.url) : String(input && input.href ? input.href : input);
  const options = Object.assign({}, from, init);
  const signal = options.signal;
  if (signal && signal.aborted) throw signal.reason;
  const headers = plainHeaders(options.headers);
  let body = options.body;
  if (body instanceof URLSearchParams) {
    body = body.toString();
    if (!Object.keys(headers).some((k) => k.toLowerCase() === "content-type")) headers["content-type"] = "application/x-www-form-urlencoded;charset=UTF-8";
  }
  if (body !== undefined && body !== null && typeof body !== "string") throw new Error("fetch: only string and URLSearchParams bodies work in Blood Type.");
  const here = answered(url, body);
  if (here) return new Response(here, { headers: { "content-type": "application/json" }, url });
  for (const k of Object.keys(headers)) if (k.toLowerCase() === "authorization") headers[k] = linearKey(url, headers[k]);
  const request: any = { method: (options.method || "GET").toUpperCase(), headers };
  if (typeof body === "string") request.body = body;
  const answer = call("Http", "Fetch", url, request).then((r) => new Response(r.body, { status: r.status, headers: r.headers, url }));
  if (!signal) return answer;
  return Promise.race([answer, new Promise<Response>((_, reject) => { signal.addEventListener("abort", () => reject(signal.reason)); })]);
}

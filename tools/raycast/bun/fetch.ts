// Stands in for runtime/fetch.ts: outside the sandbox `fetch` is Bun's own (globals.ts).
const { fetch, Headers, Response } = globalThis;
export { exchanges } from "../runtime/exchanges";
export { fetch, Headers, Response };

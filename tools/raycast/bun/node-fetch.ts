// `node-fetch` and `cross-fetch` of an extension that signs in: globals.ts sees to its tokens.
const { fetch, Headers, Request, Response, FormData, Blob, File } = globalThis;
export class FetchError extends Error {}
export class AbortError extends Error {}
export { fetch, Headers, Request, Response, FormData, Blob, File };
export default fetch;

// `node:url`.
const Url = URL, Params = URLSearchParams;
export { Url as URL, Params as URLSearchParams };
export function fileURLToPath(url: any): string {
  const text = String(url && url.href ? url.href : url);
  if (!text.startsWith("file://")) throw new Error("The URL must be of scheme file");
  return decodeURIComponent(text.slice(7));
}
export function pathToFileURL(path: string): any { return new Url("file://" + path.split("/").map(encodeURIComponent).join("/")); }
export default { URL: Url, URLSearchParams: Params, fileURLToPath, pathToFileURL };

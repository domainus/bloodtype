// What `Clipboard` and the copying actions share.
import * as host from "./host";

export const words = (v: any): string => (v === null || v === undefined ? "" : typeof v === "object" ? String(v.text || v.file || v.html || "") : String(v));
const fileOf = (content: any): string | undefined => (content && typeof content === "object" && content.file ? String(content.file).replace(/^file:\/\//, "") : undefined);

/** Services newer than the launcher the plugin may run in. */
function files(service: string, method: string, path: string): Promise<void> {
  if (typeof host.service(service)[method] !== "function") throw new Error("This version of Blood Type can only copy and paste text: update it to copy files");
  return host.call(service, method, [path]);
}

export async function copy(content: any, options?: any): Promise<void> {
  if (options && options.concealed) host.warnOnce("Clipboard.copy: `concealed` does nothing, so the copy shows in Clipboard History.");
  const file = fileOf(content);
  return file ? files("Clipboard", "WriteFiles", file) : host.call("Clipboard", "WriteText", words(content));
}
export async function paste(content: any): Promise<void> {
  const file = fileOf(content);
  return file ? files("Paste", "Files", file) : host.call("Paste", "Text", words(content));
}

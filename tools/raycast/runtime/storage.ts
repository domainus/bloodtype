// `LocalStorage` and `Cache`, both in the plugin's `Store`.
import { service } from "./host";

const LOCAL = "local:";
const store = () => service("Store");
const keys = (prefix: string): string[] => store().Keys().filter((k: string) => k.startsWith(prefix));

/** Asynchronous as Raycast's is, though the store answers at once. */
export const LocalStorage = {
  async getItem(key: string): Promise<any> { const v = store().Get(LOCAL + key); return v === null ? undefined : v; },
  async setItem(key: string, value: any): Promise<void> { store().Set(LOCAL + key, value); },
  async removeItem(key: string): Promise<void> { store().Delete(LOCAL + key); },
  async allItems(): Promise<Record<string, any>> {
    const all: Record<string, any> = {};
    for (const k of keys(LOCAL)) all[k.slice(LOCAL.length)] = store().Get(k);
    return all;
  },
  async clear(): Promise<void> { for (const k of keys(LOCAL)) store().Delete(k); },
};

const subscribers: { prefix: string; fn: (key: string | undefined, data: string | undefined) => void }[] = [];

/** Raycast's `Cache`, without a limit on its size. */
export class Cache {
  prefix: string;
  constructor(options?: { namespace?: string; capacity?: number }) { this.prefix = "cache:" + ((options && options.namespace) || "") + ":"; }
  get isEmpty(): boolean { return keys(this.prefix).length === 0; }
  get(key: string): string | undefined { const v = store().Get(this.prefix + key); return v === null ? undefined : v; }
  has(key: string): boolean { return this.get(key) !== undefined; }
  set(key: string, data: string): void { store().Set(this.prefix + key, data); this.tell(key, data); }
  remove(key: string): boolean {
    const had = this.has(key);
    store().Delete(this.prefix + key);
    if (had) this.tell(key, undefined);
    return had;
  }
  clear(options?: { notifySubscribers: boolean }): void {
    for (const k of keys(this.prefix)) store().Delete(k);
    if (!options || options.notifySubscribers) this.tell(undefined, undefined);
  }
  subscribe(fn: (key: string | undefined, data: string | undefined) => void): () => void {
    const entry = { prefix: this.prefix, fn };
    subscribers.push(entry);
    return () => { const i = subscribers.indexOf(entry); if (i >= 0) subscribers.splice(i, 1); };
  }
  tell(key: string | undefined, data: string | undefined): void {
    for (const s of subscribers.slice()) if (s.prefix === this.prefix) s.fn(key, data);
  }
}

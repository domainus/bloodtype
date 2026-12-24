// `node:events`.
export class EventEmitter {
  handlers: Record<string, any[]> = {};
  on(name: string, fn: any): this { (this.handlers[name] = this.handlers[name] || []).push(fn); return this; }
  once(name: string, fn: any): this {
    const first = (...args: any[]) => { this.off(name, first); fn(...args); };
    return this.on(name, first);
  }
  off(name: string, fn: any): this { this.handlers[name] = (this.handlers[name] || []).filter((h) => h !== fn); return this; }
  emit(name: string, ...args: any[]): boolean {
    const all = (this.handlers[name] || []).slice();
    for (const fn of all) fn(...args);
    return all.length > 0;
  }
  addListener(name: string, fn: any): this { return this.on(name, fn); }
  removeListener(name: string, fn: any): this { return this.off(name, fn); }
  removeAllListeners(name?: string): this { if (name) delete this.handlers[name]; else this.handlers = {}; return this; }
  listenerCount(name: string): number { return (this.handlers[name] || []).length; }
}
export default EventEmitter;

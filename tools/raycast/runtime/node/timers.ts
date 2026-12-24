// `node:timers`: the globals.
declare const setInterval: any, clearInterval: any, setImmediate: any;
const start = (fn: any, ms?: number, ...args: any[]): any => setTimeout(fn, ms, ...args);
const stop = (id: any): void => { clearTimeout(id); };
const again = (fn: any, ms?: number, ...args: any[]): any => setInterval(() => fn(...args), ms);
const stopAgain = (id: any): void => { clearInterval(id); };
const soon = (fn: any, ...args: any[]): any => setImmediate(fn, ...args);
export { start as setTimeout, stop as clearTimeout, again as setInterval, stopAgain as clearInterval, soon as setImmediate, stop as clearImmediate };
export default { setTimeout: start, clearTimeout: stop, setInterval: again, clearInterval: stopAgain, setImmediate: soon, clearImmediate: stop };

// `node:timers/promises`.
const wait = (ms?: number, value?: any): Promise<any> => new Promise((resolve) => { setTimeout(() => resolve(value), ms || 0); });
export { wait as setTimeout };
export const setImmediate = (value?: any): Promise<any> => wait(0, value);
export default { setTimeout: wait, setImmediate };

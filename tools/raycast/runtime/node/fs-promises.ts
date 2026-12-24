// `node:fs/promises`.
import { constants, promises } from "./fs";
export const { readFile, writeFile, appendFile, readdir, stat, lstat, access, mkdir, unlink, rm, rmdir, rename, copyFile } = promises;
export { constants };
export default Object.assign({ constants }, promises);

// `node:os`, from what `Environment` says.
import { service } from "../host";

const environment = () => service("Environment").Get() || {};
export const platform = (): string => (environment().platform === "linux" ? "linux" : "darwin");
export const type = (): string => (platform() === "linux" ? "Linux" : "Darwin");
export const release = (): string => "";
export const arch = (): string => "";
export const hostname = (): string => "localhost";
export const tmpdir = (): string => "/tmp";
/** The support folder is inside the home folder, which is how a plugin can tell where that is. */
export function homedir(): string {
  const found = /^(\/Users\/[^/]+|(?:\/var)?\/home\/[^/]+|\/root)(?:\/|$)/.exec(environment().supportPath || "");
  return found ? found[1] : "~";
}
export const userInfo = (): any => ({ username: homedir().split("/").pop(), homedir: homedir(), shell: null, uid: -1, gid: -1 });
export const cpus = (): any[] => [];
export const EOL = "\n";
export default { platform, type, release, arch, hostname, tmpdir, homedir, userInfo, cpus, EOL };

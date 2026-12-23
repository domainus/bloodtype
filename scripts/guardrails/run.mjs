// Runs every guardrail and exits non-zero if any fails.
import { contractCheck } from "./contract-check.mjs";
import { fileSizeCheck } from "./file-size.mjs";
import { pluginCheck } from "./plugin-check.mjs";
import { privateStringsCheck } from "./private-strings.mjs";

const results = [fileSizeCheck(), privateStringsCheck(), pluginCheck(), contractCheck()];
process.exit(results.every(Boolean) ? 0 : 1);

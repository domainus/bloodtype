// Runs every cheap guardrail and exits non-zero if any fails. See ARCHITECTURE.md §4.
import { archCheck } from "./arch-check.mjs";
import { externalOpenCheck } from "./external-open.mjs";
import { fileSizeCheck } from "./file-size.mjs";
import { pluginCheck } from "./plugin-check.mjs";
import { privateStringsCheck } from "./private-strings.mjs";
import { tablesCheck } from "./tables-check.mjs";

const results = [archCheck(), fileSizeCheck(), externalOpenCheck(), privateStringsCheck(), pluginCheck(), tablesCheck()];
process.exit(results.every(Boolean) ? 0 : 1);

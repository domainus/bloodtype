// Runs every cheap guardrail and exits non-zero if any fails. See ARCHITECTURE.md §4.
import { archCheck } from "./arch-check.mjs";
import { pluginCheck } from "./plugin-check.mjs";
import { tablesCheck } from "./tables-check.mjs";

const results = [archCheck(), pluginCheck(), tablesCheck()];
process.exit(results.every(Boolean) ? 0 : 1);

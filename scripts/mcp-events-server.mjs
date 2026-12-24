#!/usr/bin/env node
// A small MCP server with MCP Events, for trying `{ mcp, event }` background tasks: few real servers send
// events yet. It reports `issue.created` for each issue made with its `create_issue` tool, and for each
// line added to its file by hand.
//
// In OpenCode's opencode.json:
//   "mcp": { "issues": { "type": "local", "command": ["node", "<this file>", "/tmp/issues.jsonl"] } }
// Then:
//   echo '{"title":"Search is slow","team":"ENG"}' >> /tmp/issues.jsonl
// Making `/tmp/issues.jsonl.end` has it refuse everyone who listens, as a server does when access is revoked.
import { appendFileSync, existsSync, readFileSync, watchFile } from "node:fs";
import { createInterface } from "node:readline";

const file = process.argv[2] ?? "/tmp/issues.jsonl";
const VERSION = "2026-07-28";
const EVENTS = "io.modelcontextprotocol/events";
const SUBSCRIPTION = "io.modelcontextprotocol/subscriptionId";

const send = (message) => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", ...message }) + "\n");
const notify = (kind, id, params) => send({ method: `notifications/events/${kind}`, params: { ...params, _meta: { [SUBSCRIPTION]: id } } });
const issues = () => (existsSync(file) ? readFileSync(file, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)) : []);

// Request id -> { at, team }: how many issues it has seen, and the only team it wants.
const streams = new Map();

function flush() {
  if (existsSync(`${file}.end`)) {
    for (const id of streams.keys()) {
      notify("terminated", id, { error: { code: -32024, message: "Access revoked" } });
      send({ id, result: { resultType: "complete" } });
    }
    streams.clear();
  }
  const all = issues();
  for (const [id, stream] of streams) {
    while (stream.at < all.length) {
      const { title, team = "ENG", at = new Date().toISOString() } = all[stream.at++];
      if (stream.team && team !== stream.team) continue;
      notify("event", id, { eventId: `issue-${stream.at}`, name: "issue.created", timestamp: at, data: { title, team }, cursor: String(stream.at) });
    }
  }
}
for (const watched of [file, `${file}.end`]) watchFile(watched, { interval: 200 }, flush);
setInterval(() => { for (const [id, stream] of streams) notify("heartbeat", id, { cursor: String(stream.at) }); }, 10000);

const text = { type: "string" };
const listed = { resultType: "complete", ttlMs: 0, cacheScope: "private" };
const answers = {
  "server/discover": () => ({ ...listed, supportedVersions: [VERSION], capabilities: { tools: {}, extensions: { [EVENTS]: {} } }, serverInfo: { name: "issues", title: "Issues", version: "1.0.0" } }),
  "tools/list": () => ({ ...listed, tools: [{ name: "create_issue", description: "Create an issue", inputSchema: { type: "object", properties: { title: text, team: text }, required: ["title"] } }] }),
  "tools/call": ({ arguments: a = {} }) => {
    appendFileSync(file, JSON.stringify({ title: a.title, team: a.team ?? "ENG", at: new Date().toISOString() }) + "\n");
    flush();
    return { resultType: "complete", content: [{ type: "text", text: "created" }] };
  },
  "events/list": () => ({
    resultType: "complete",
    events: [{ name: "issue.created", description: "An issue was created", delivery: ["push"], inputSchema: { type: "object", properties: { team: text } }, payloadSchema: { type: "object", properties: { title: text, team: text } } }],
  }),
};

createInterface({ input: process.stdin }).on("line", (line) => {
  const { id, method, params = {} } = JSON.parse(line);
  if (method === "notifications/cancelled") return void streams.delete(params.requestId);
  if (id === undefined) return;
  if (method === "events/stream") {
    // From where it left off, or from now.
    const at = params.cursor == null ? issues().length : Number(params.cursor);
    streams.set(id, { at, team: params.arguments?.team });
    notify("active", id, { cursor: String(at), truncated: false, heartbeatMs: 30000 });
    return flush();
  }
  const answer = answers[method];
  if (answer) send({ id, result: answer(params) });
  else send({ id, error: { code: -32601, message: "Method not found" } });
});

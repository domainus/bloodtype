#!/usr/bin/env node
// A stand-in for OpenCode's local service, for driving Quick AI without OpenCode or a model
// (as opencode-rune's `--fixture` plays scripted replies). It speaks the routes Quick AI uses
// (`crates/rycast-ai`): `GET /api/info`, `POST /api/session`, `…/prompt`, `…/interrupt`,
// `…/permission/:id/reply`, `…/model`, the model list (`GET /api/model`, `/api/model/default`,
// `/api/provider`), the `GET /api/event` stream, and the client-MCP WebSocket, where it
// is the MCP *client*: it lists Rycast's tools and calls them, as Code Mode would.
//
//   node scripts/fake-opencode.mjs [--port 4199] [--password secret]
//   OPENCODE_SERVER_URL=http://127.0.0.1:4199 OPENCODE_SERVER_PASSWORD=secret rycast
//
// Replies are scripted by the question:
//   - "open <app>"   searches with tools.rycast.search, asks permission for rycast_run (as
//                    OpenCode's own rules would), then runs the top hit.
//   - "give <app> the alias <word>"  searches, asks permission for rycast_aliases_set, sets it.
//   - "hotkeys"      lists hotkeys with tools.rycast.hotkeys_list and summarizes them.
//   - "fail"         ends the run with an error.
//   - "look around"  thinks, runs three slow tools in a row, then answers with a code block (to
//                    watch the status line).
//   - "Fix … grammar…: <text>"  answers with <text> tidied (a headless `ai.ask` chain).
//   - "Explain this: <text>"    explains <text> in a few lines (the Explain Selection demo).
//   - "which model"  says which model the session is on (to check ⌘P's pick reached it).
//   - "my linear issues" / "open issues"  runs a Code Mode program (`execute`) that calls tools.linear.list_issues,
//                    then lists them (an answer ⌘K → Save as Command can keep).
//   - in a session scoped to MCP servers ("@linear …", "Ask Linear"), any question first says
//     which servers' tools the session was given (from its permission rules), as OpenCode
//     would only show those.
//
// `GET /api/mcp` lists three MCP servers: linear and github connected, sentry needing sign-in.
// `POST /api/rpc/rycast.mcp/call` plays Rycast's bridge plugin (crates/rycast-ai/opencode/):
// `linear_list_issues` answers with fake issues, any other tool is not found.
//   - anything else  streams a short Markdown answer, word by word.

import { createServer } from "node:http";
import { createHash, randomUUID } from "node:crypto";

const arg = (name, fallback) => {
  const i = process.argv.indexOf(name);
  return i > 0 ? process.argv[i + 1] : fallback;
};
const port = Number(arg("--port", "4199"));
const password = arg("--password", "");
const log = (...a) => console.error("[fake-opencode]", ...a);

const streams = new Set();
const sessions = new Map(); // id -> { directory, model, run: { cancelled, waiting } }

// What a user with two providers signed in might see, oldest first as OpenCode lists them.
const providers = [
  { id: "anthropic", name: "Anthropic", activation: "auto", package: "" },
  { id: "openai", name: "OpenAI", activation: "auto", package: "" },
];
const modelInfo = (providerID, id, name, released, extra = {}) => ({
  id, modelID: id, providerID, name, capabilities: { tools: true, input: ["text"], output: ["text"] }, variants: [],
  time: { released }, cost: [], status: "active", enabled: true, limit: { context: 200000, output: 32000 }, ...extra,
});
const models = [
  modelInfo("anthropic", "claude-haiku-4-5", "Claude Haiku 4.5", 1760000000000),
  modelInfo("anthropic", "claude-sonnet-4-5", "Claude Sonnet 4.5", 1759000000000),
  modelInfo("anthropic", "claude-opus-4-5", "Claude Opus 4.5", 1764000000000),
  modelInfo("openai", "gpt-5.1", "GPT-5.1", 1762000000000),
  modelInfo("openai", "gpt-5.1-codex", "GPT-5.1 Codex", 1763000000000),
  // A speed of another model, and a disabled one: neither belongs in the menu.
  modelInfo("openai", "gpt-5.1-fast", "GPT-5.1 Fast", 1762000000001, { experimental: { speed: { base: "gpt-5.1", id: "fast", faster: true } } }),
  modelInfo("openai", "gpt-4o", "GPT-4o", 1715000000000, { enabled: false }),
].sort((a, b) => a.time.released - b.time.released);
const defaultModel = { providerID: "anthropic", id: "claude-sonnet-4-5" };
const located = (url, data) => ({ location: { directory: url.searchParams.get("location[directory]") ?? "/" }, data });
const modelName = (ref) => models.find((m) => m.providerID === ref?.providerID && m.id === ref?.id)?.name ?? `${ref?.providerID}/${ref?.id}`;
// What `GET /api/mcp` lists (`Mcp.Server`), Rycast's own client-hosted server among them.
const mcpServers = [
  { name: "linear", title: "Linear", status: { status: "connected" } },
  { name: "github", title: "GitHub", status: { status: "connected" } },
  { name: "sentry", status: { status: "needs_auth", error: "sign in required" }, integrationID: "int_sentry" },
  { name: "rycast", status: { status: "connected" } },
];
// OpenCode's wildcard (`packages/core/src/util/wildcard.ts`): `*` any run, `?` one character.
const wild = (input, pattern) => new RegExp("^" + pattern.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*").replace(/\?/g, ".") + "$").test(input);
// The servers whose tools a session sees: the last rule matching `<server>_x` wins.
const visible = (rules) =>
  mcpServers.filter((m) => {
    let effect = "allow";
    for (const r of rules ?? []) if (wild(`${m.name}_x`, r.action)) effect = r.effect;
    return effect !== "deny";
  }).map((m) => m.name);
let mcp = null; // the connected client-MCP socket
let mcpId = 0;
const mcpWaiting = new Map();

const emit = (type, data) => {
  const line = `data: ${JSON.stringify({ type, data, id: randomUUID(), created: Date.now() })}\n\n`;
  for (const res of streams) res.write(line);
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function authorized(req) {
  if (!password) return true;
  const want = "Basic " + Buffer.from(`opencode:${password}`).toString("base64");
  return req.headers.authorization === want;
}

function json(res, status, body) {
  const text = JSON.stringify(body);
  res.writeHead(status, { "content-type": "application/json", "content-length": Buffer.byteLength(text) });
  res.end(text);
}

const readBody = (req) =>
  new Promise((resolve) => {
    let b = "";
    req.on("data", (c) => (b += c));
    req.on("end", () => {
      try {
        resolve(b ? JSON.parse(b) : {});
      } catch {
        resolve({});
      }
    });
  });

// --- The client MCP side: Rycast serves, we call. ---------------------------------------------

function wsSend(socket, text) {
  const payload = Buffer.from(text);
  let head;
  if (payload.length < 126) head = Buffer.from([0x81, payload.length]);
  else if (payload.length < 65536) {
    head = Buffer.alloc(4);
    head[0] = 0x81;
    head[1] = 126;
    head.writeUInt16BE(payload.length, 2);
  } else {
    head = Buffer.alloc(10);
    head[0] = 0x81;
    head[1] = 127;
    head.writeBigUInt64BE(BigInt(payload.length), 2);
  }
  socket.write(Buffer.concat([head, payload]));
}

function mcpRequest(method, params) {
  if (!mcp) return Promise.reject(new Error("Rycast's tools aren't connected"));
  const id = ++mcpId;
  wsSend(mcp, JSON.stringify({ jsonrpc: "2.0", id, method, params }));
  return new Promise((resolve, reject) => mcpWaiting.set(id, { resolve, reject }));
}

async function callTool(session, name, args) {
  const result = await mcpRequest("tools/call", { name, arguments: args, _meta: { "ai.opencode/sessionID": session } });
  const text = result?.content?.[0]?.text ?? "";
  return { failed: !!result?.isError, text, json: (() => { try { return JSON.parse(text); } catch { return null; } })() };
}

function attachMcp(socket) {
  mcp = socket;
  let buffer = Buffer.alloc(0);
  socket.on("data", (chunk) => {
    buffer = Buffer.concat([buffer, chunk]);
    while (buffer.length >= 2) {
      const opcode = buffer[0] & 0x0f;
      const masked = (buffer[1] & 0x80) !== 0;
      let len = buffer[1] & 0x7f;
      let at = 2;
      if (len === 126) { if (buffer.length < 4) return; len = buffer.readUInt16BE(2); at = 4; }
      else if (len === 127) { if (buffer.length < 10) return; len = Number(buffer.readBigUInt64BE(2)); at = 10; }
      const need = at + (masked ? 4 : 0) + len;
      if (buffer.length < need) return;
      const mask = masked ? buffer.subarray(at, at + 4) : null;
      const payload = Buffer.from(buffer.subarray(at + (masked ? 4 : 0), need));
      if (mask) for (let i = 0; i < payload.length; i++) payload[i] ^= mask[i % 4];
      buffer = buffer.subarray(need);
      if (opcode === 0x8) { socket.end(); return; }
      if (opcode !== 0x1) continue;
      const msg = JSON.parse(payload.toString());
      const waiting = mcpWaiting.get(msg.id);
      if (waiting) {
        mcpWaiting.delete(msg.id);
        msg.error ? waiting.reject(new Error(msg.error.message)) : waiting.resolve(msg.result);
      }
    }
  });
  socket.on("close", () => { if (mcp === socket) mcp = null; log("Rycast's tools disconnected"); });
  socket.on("error", () => {});
  (async () => {
    const init = await mcpRequest("initialize", { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "fake-opencode", version: "0" } });
    wsSend(socket, JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }));
    const list = await mcpRequest("tools/list", {});
    log(`Rycast attached (${init.serverInfo.name}), tools: ${list.tools.map((t) => t.name).join(", ")}`);
  })().catch((e) => log("MCP handshake failed:", e.message));
}

// --- Scripted runs. -----------------------------------------------------------------------------

async function stream(session, run, text) {
  const message = "msg_" + randomUUID().slice(0, 8);
  let ordinal = 0;
  for (const word of text.split(/(?<=\s)/)) {
    if (run.cancelled) return false;
    emit("session.text.delta", { sessionID: session, assistantMessageID: message, ordinal: ordinal++, delta: word });
    await sleep(35);
  }
  return true;
}

function permission(session, run, action, resources, message) {
  const id = "per_" + randomUUID().slice(0, 8);
  emit("permission.asked", { id, sessionID: session, action, resources, message });
  return new Promise((resolve) => (run.waiting = { id, resolve }));
}

async function tool(session, name, args, slow = 0) {
  const call = "call_" + randomUUID().slice(0, 8);
  emit("session.tool.input.started", { sessionID: session, id: call, name: `rycast_${name}` });
  emit("session.tool.called", { sessionID: session, id: call, input: args });
  await sleep(slow);
  try {
    const out = await callTool(session, name, args);
    emit(out.failed ? "session.tool.failed" : "session.tool.success", { sessionID: session, id: call });
    return out;
  } catch (e) {
    emit("session.tool.failed", { sessionID: session, id: call });
    return { failed: true, text: e.message, json: null };
  }
}

const issues = [
  { identifier: "RY-12", title: "Saved commands show their result as Markdown", state: "In Progress" },
  { identifier: "RY-9", title: "Ask Linear from the root search", state: "Todo" },
  { identifier: "RY-4", title: "Settings → AI: pick which models show", state: "Backlog" },
];

// What the bridge plugin's `call` would answer: `{ output, text }`, or an RpcError.
function mcpCall(input) {
  if (!sessions.has(input?.sessionID)) return [404, { _tag: "SessionNotFoundError", message: `Session not found: ${input?.sessionID}` }];
  if (input.tool === "linear_list_issues") return [200, { output: { output: null, text: JSON.stringify(issues) } }];
  return [400, { type: "not_found", message: `OpenCode has no MCP tool ${input.tool}`, data: { tool: input.tool } }];
}

// A Code Mode run: OpenCode's `execute` tool with the program as `code`.
async function program(session, code) {
  const call = "call_" + randomUUID().slice(0, 8);
  emit("session.tool.input.started", { sessionID: session, id: call, name: "execute" });
  emit("session.tool.called", { sessionID: session, id: call, input: { code } });
  await sleep(700);
  emit("session.tool.success", { sessionID: session, id: call });
}

/// A question with files: says what came, as a model that can see them would start.
async function describe(session, run, files) {
  emit("session.execution.started", { sessionID: session });
  await sleep(300);
  const size = (f) => {
    const bytes = Buffer.from(f.data, "base64");
    if (f.mime === "image/png" && bytes.length > 24) return ` ${bytes.readUInt32BE(16)}×${bytes.readUInt32BE(20)} px`;
    return ` ${(bytes.length / 1024).toFixed(1)} KB`;
  };
  const lines = files.map((f) => `- **${f.name}** (${f.mime},${size(f)})`).join("\n");
  if (await stream(session, run, `I got ${files.length === 1 ? "one file" : `${files.length} files`}:\n\n${lines}`)) emit("session.execution.succeeded", { sessionID: session });
}

async function play(session, run, text) {
  emit("session.execution.started", { sessionID: session });
  emit("session.reasoning.started", { sessionID: session });
  await sleep(400);
  const q = text.toLowerCase();
  const done = () => !run.cancelled && emit("session.execution.succeeded", { sessionID: session });
  const rules = sessions.get(session)?.permissions;
  if (rules?.length) {
    const seen = visible(rules).filter((n) => n !== "rycast");
    if (!(await stream(session, run, `*This chat can use ${seen.map((n) => "`" + n + "`").join(", ")} (and Rycast); your other MCP servers are hidden from it.*\n\n`))) return;
  }
  if (q.includes("fail")) {
    await stream(session, run, "Let me try… ");
    emit("session.execution.failed", { sessionID: session, error: { message: "The model provider returned an error (fake)." } });
    return;
  }
  if (/\b(linear|open) issues\b/.test(q)) {
    if (!(await stream(session, run, "Checking Linear…\n\n"))) return;
    await program(session, 'const issues = await tools.linear.list_issues({ assignee: "me" })\nissues.map((i) => `${i.identifier} ${i.title} (${i.state})`)');
    const lines = issues.map((i) => `- **${i.identifier}** ${i.title} (${i.state})`).join("\n");
    if (await stream(session, run, `You have ${issues.length} open issues:\n\n${lines}`)) done();
    return;
  }
  const open = q.match(/\bopen\s+(.+)/);
  if (open) {
    const target = open[1].replace(/[.?!]+$/, "").trim();
    if (!(await stream(session, run, `I'll find **${target}** and open it.\n\n`))) return;
    const found = await tool(session, "search", { query: target, limit: 3 });
    const hit = found.json?.items?.[0];
    if (!hit) {
      await stream(session, run, `Rycast found nothing called “${target}”.`);
      return done();
    }
    const answer = await permission(session, run, "rycast_run", [hit.action], `Open ${hit.title} with Rycast`);
    if (run.cancelled) return;
    if (answer === "reject") {
      await stream(session, run, "OK, I won't open it.");
      return done();
    }
    const ran = await tool(session, "run", { action: hit.action });
    await stream(session, run, ran.failed ? `Rycast couldn't open it: ${ran.json?.message ?? ran.text}` : `Opened **${hit.title}** (\`${hit.action}\`).`);
    return done();
  }
  const alias = q.match(/give\s+(.+?)\s+the alias\s+(\S+)/);
  if (alias) {
    const [, target, word] = alias;
    if (!(await stream(session, run, `Looking up **${target}**…\n\n`))) return;
    const found = await tool(session, "search", { query: target, limit: 1 });
    const hit = found.json?.items?.[0];
    if (!hit) {
      await stream(session, run, `Rycast found nothing called “${target}”.`);
      return done();
    }
    const answer = await permission(session, run, "rycast_aliases_set", [`${hit.action} → ${word}`], `Give ${hit.title} the alias “${word}”`);
    if (run.cancelled) return;
    if (answer === "reject") {
      await stream(session, run, "OK, I left your aliases alone.");
      return done();
    }
    const set = await tool(session, "aliases_set", { action: hit.action, alias: word });
    await stream(session, run, set.failed ? `That didn't work: ${set.json?.message ?? set.text}` : `Done. Type **${word}** in Rycast to open ${hit.title}.`);
    return done();
  }
  if (q.includes("look around")) {
    await sleep(1200);
    for (const [name, args] of [["search", { query: "safari", limit: 3 }], ["hotkeys_list", {}], ["search", { query: "terminal", limit: 3 }]]) {
      if (run.cancelled) return;
      await tool(session, name, args, 900);
      await sleep(300);
    }
    const answer =
      "I looked through your apps and hotkeys. **Safari** and **Terminal** are both installed, and only the launcher has a hotkey.\n\n" +
      "To give Safari one from a shell:\n\n```sh\nrycast hotkeys bind app:Safari alt+s\n```\n\nOr ask me and I'll do it.";
    if (await stream(session, run, answer)) done();
    return;
  }
  if (q.includes("hotkey")) {
    if (!(await stream(session, run, "Here are your hotkeys:\n\n"))) return;
    const listed = await tool(session, "hotkeys_list", {});
    const lines = (listed.json?.hotkeys ?? []).map((h) => `${h.chord ?? "(none)"}  ${h.title}`).join("\n");
    await stream(session, run, "```\n" + (lines || "(none)") + "\n```\n\nAsk me to bind one if you'd like.");
    return done();
  }
  const fix = text.match(/^Fix [^:]*grammar[^:]*:\s*([\s\S]*)$/i);
  if (fix) {
    const fixed = fix[1]
      .trim()
      .replace(/\bteh\b/g, "the")
      .replace(/\bi\b/g, "I")
      .replace(/\bme and him goes\b/gi, "he and I go")
      .replace(/^./, (c) => c.toUpperCase())
      .replace(/([^.!?])$/, "$1.");
    if (await stream(session, run, fixed)) done();
    return;
  }
  const explain = text.match(/^Explain this:\s*([\s\S]*)$/i);
  if (explain) {
    const quoted = explain[1].trim().split(/\s+/).slice(0, 8).join(" ");
    const answer =
      `**“${quoted}…”** in plain words:\n\n` +
      "- It says what the selected text is about, one idea at a time.\n" +
      "- Any jargon is spelled out.\n\n" +
      "Ask a follow-up below, or press ⌘↵ to paste this.";
    if (await stream(session, run, answer)) done();
    return;
  }
  if (q.includes("which model")) {
    const s = sessions.get(session);
    if (await stream(session, run, `This session is on **${modelName(s?.model ?? defaultModel)}**${s?.model ? "" : " (OpenCode's default)"}.`)) done();
    return;
  }
  const answer =
    "## Short answer\n\nRycast's Quick AI hands your question to **OpenCode**, which answers with your *default model*.\n\n" +
    "It can also use Rycast itself:\n\n- search and open apps\n- run commands and plugin actions\n- set `hotkeys` and aliases\n\n" +
    "| Key | Does |\n| --- | --- |\n| ↵ | send |\n| ⌘↵ | paste the answer |\n| ⌘. | stop |\n\n" +
    "```sh\nrycast ai ask \"what can you do\"\n```\n\n" +
    "> Answers stay in [Chat History](https://github.com/ryanmiville/rycast) (⌘Y).";
  if (await stream(session, run, answer)) done();
}

// --- HTTP. --------------------------------------------------------------------------------------

const server = createServer(async (req, res) => {
  const url = new URL(req.url, "http://localhost");
  if (!authorized(req)) return json(res, 401, { message: "unauthorized" });
  const parts = url.pathname.split("/").filter(Boolean); // api, session, id, ...
  if (req.method === "GET" && url.pathname === "/api/info") return json(res, 200, { data: { name: "opencode", version: "fake" } });
  if (req.method === "GET" && url.pathname === "/api/event") {
    res.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-cache" });
    res.write(`data: ${JSON.stringify({ type: "server.connected", data: {} })}\n\n`);
    streams.add(res);
    const beat = setInterval(() => res.write(`data: ${JSON.stringify({ type: "server.heartbeat", data: {} })}\n\n`), 15000);
    req.on("close", () => { clearInterval(beat); streams.delete(res); });
    return;
  }
  if (req.method === "GET" && url.pathname === "/api/model") return json(res, 200, located(url, models));
  if (req.method === "GET" && url.pathname === "/api/model/default") return json(res, 200, located(url, models.find((m) => m.providerID === defaultModel.providerID && m.id === defaultModel.id)));
  if (req.method === "GET" && url.pathname === "/api/provider") return json(res, 200, located(url, providers));
  if (req.method === "GET" && url.pathname === "/api/mcp") return json(res, 200, located(url, mcpServers));
  if (req.method === "POST" && url.pathname === "/api/rpc/rycast.mcp/call") {
    const body = await readBody(req);
    const [status, answer] = mcpCall(body?.input);
    log(`mcp call ${body?.input?.tool} in ${body?.input?.sessionID}: ${status}`);
    return json(res, status, answer);
  }
  if (req.method === "POST" && url.pathname === "/api/session") {
    const body = await readBody(req);
    const id = "ses_" + randomUUID().slice(0, 12);
    sessions.set(id, { directory: body?.location?.directory, model: body?.model, permissions: body?.permissions, run: null });
    log(`session ${id} in ${body?.location?.directory}${body?.model ? ` on ${body.model.providerID}/${body.model.id}` : ""}${body?.permissions ? ` with rules ${JSON.stringify(body.permissions)}` : ""}`);
    return json(res, 200, { data: { id } });
  }
  if (req.method === "POST" && parts[0] === "api" && parts[1] === "session" && parts.length >= 4) {
    const s = sessions.get(parts[2]);
    if (!s) return json(res, 404, { message: `no session ${parts[2]}` });
    const sid = parts[2];
    if (parts[3] === "prompt") {
      const body = await readBody(req);
      log(`prompt in ${sid}: ${body.text}`);
      // Files ride inline (`Prompt.files`): checked as OpenCode checks them, then described.
      const files = body.files ?? [];
      for (const f of files) {
        if (typeof f.data !== "string" || f.data.length % 4 !== 0 || !/^[A-Za-z0-9+/]*={0,2}$/.test(f.data) || f.source?.type !== "inline" || !f.mime)
          return json(res, 400, { message: `bad file attachment ${f.name ?? ""}` });
        log(`  file ${f.name} (${f.mime}, ${Buffer.from(f.data, "base64").length} bytes)`);
      }
      const run = { cancelled: false, waiting: null };
      s.run = run;
      json(res, 200, { data: {} });
      (files.length ? describe(sid, run, files) : play(sid, run, body.text ?? "")).catch((e) => emit("session.execution.failed", { sessionID: sid, error: { message: e.message } }));
      return;
    }
    if (parts[3] === "model") {
      const body = await readBody(req);
      s.model = body.model;
      log(`session ${sid} switched to ${body.model?.providerID}/${body.model?.id}`);
      res.writeHead(204);
      return res.end();
    }
    if (parts[3] === "interrupt") {
      if (s.run) {
        s.run.cancelled = true;
        s.run.waiting?.resolve("reject");
      }
      emit("session.execution.interrupted", { sessionID: sid, reason: "user" });
      return json(res, 200, { data: {} });
    }
    if (parts[3] === "permission" && parts[5] === "reply") {
      const body = await readBody(req);
      const waiting = s.run?.waiting;
      if (!waiting || waiting.id !== parts[4]) return json(res, 404, { message: "no such request" });
      s.run.waiting = null;
      emit("permission.replied", { sessionID: sid, requestID: parts[4], reply: body.decision });
      log(`permission ${parts[4]}: ${body.decision}`);
      waiting.resolve(body.decision);
      return json(res, 200, { data: {} });
    }
  }
  json(res, 404, { message: `no route ${req.method} ${url.pathname}` });
});

server.on("upgrade", (req, socket) => {
  const url = new URL(req.url, "http://localhost");
  if (!authorized(req) || url.pathname !== "/api/experimental/client-mcp") {
    socket.end("HTTP/1.1 401 Unauthorized\r\n\r\n");
    return;
  }
  const accept = createHash("sha1").update(req.headers["sec-websocket-key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest("base64");
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  log(`client MCP "${url.searchParams.get("name")}" for ${url.searchParams.get("location[directory]")}`);
  attachMcp(socket);
});

server.listen(port, "127.0.0.1", () => log(`listening on http://127.0.0.1:${port}`));

// The extension in a real browser, by hand: `BLOODTYPE=/path/to/bloodtype CHROME=/path/to/chrome bun
// browser-extension/test/chrome.mjs`. Chrome runs headless with a profile of its own in a temporary folder, and starts
// the real `bloodtype browser-host`; this script plays the app at the other end of the control socket.
import { spawn } from "node:child_process";
import { chmodSync, cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer as http } from "node:http";
import { createServer as net } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

const { BLOODTYPE, CHROME } = process.env;
if (!BLOODTYPE || !CHROME) throw new Error("set BLOODTYPE and CHROME");
const dir = mkdtempSync(join(tmpdir(), "bt-chrome-"));
const [profile, home, extension] = ["profile", "home", "extension"].map((n) => { const p = join(dir, n); mkdirSync(p, { recursive: true }); return p; });
cpSync(join(import.meta.dir, ".."), extension, { recursive: true, filter: (p) => !/\/test(\/|$)/.test(p) });
mkdirSync(join(profile, "NativeMessagingHosts"), { recursive: true });
mkdirSync(join(home, "data"), { recursive: true });
const starter = join(dir, "host.sh");
writeFileSync(starter, `#!/bin/sh\nexport BLOODTYPE_HOME='${home}'\nexec '${BLOODTYPE}' browser-host\n`);
chmodSync(starter, 0o755);
writeFileSync(join(profile, "NativeMessagingHosts", "bloodtype.browser.json"), JSON.stringify({ name: "bloodtype.browser", description: "test", path: starter, type: "stdio", allowed_origins: ["chrome-extension://oajobddidgnhelmeelkilfcbpmjmllkl/"] }));

// The app's end of the socket.
let n = 1, waiting = null, queue = [{ type: "state", app: true, on: true }];
const heard = [];
const listeners = new Set();
const flush = () => { if (!waiting || !queue.length) return; waiting.end(`${JSON.stringify({ reply: "answer", text: JSON.stringify({ last: n++, lines: queue }) })}\n`); waiting = null; queue = []; };
net((c) => {
    let text = "";
    c.on("error", () => {});
    c.on("data", (d) => {
        text += d;
        if (!text.endsWith("\n")) return;
        const asked = JSON.parse(text);
        if (asked.command === "browser.next") { waiting = c; flush(); return; }
        heard.push(asked.said);
        for (const l of listeners) l(asked.said);
        c.end('{"reply":"done","message":"heard"}\n');
    });
}).listen(join(home, "data", "control.sock"));
const until = (is) => new Promise((done, fail) => {
    const old = heard.find(is);
    if (old) return done(old);
    const t = setTimeout(() => { listeners.delete(l); fail(new Error(`nothing came; heard ${JSON.stringify(heard).slice(-600)}`)); }, 15_000);
    const l = (m) => { if (is(m)) { clearTimeout(t); listeners.delete(l); done(m); } };
    listeners.add(l);
});
let id = 0;
const order = (o) => { const mine = ++id; queue.push({ type: "order", id: mine, ...o }); flush(); return until((m) => m.type === "result" && m.id === mine); };

const PAGE = `<!doctype html><title>Shop</title><body><nav>Frame</nav><main><h1>Best <em>ramen</em></h1><p>Read <a href="/more">more</a>.</p>
<p style="display:none">HIDDEN WORDS</p><p style="opacity:0">HIDDEN WORDS</p><div id=s></div>
<form method=post action=/sent><label>Name <input name=name></label><input type=password name=p value=s3cret><input name=cardnumber value=4111><button>Continue</button></form>
<form action=/find><input type=search name=q><button>Go</button></form><div contenteditable=true aria-label=Note></div>
<button type=button onclick="document.title='clicked'">Show</button><a id=away href="http://127.0.0.1:0/">Away</a></main>
<script>s.attachShadow({mode:'open'}).innerHTML='<p>In the shadow</p>';away.href=location.href.replace('localhost','127.0.0.1')</script>`;
const posts = [];
const web = http((q, a) => { if (q.method === "POST") posts.push(q.url); a.setHeader("content-type", "text/html"); a.end(PAGE); }).listen(0);
const port = web.address().port;
const site = `localhost:${port}`;

const chrome = spawn(CHROME, ["--headless=new", `--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--password-store=basic", "--disable-background-networking", "--disable-sync", "--disable-component-update", "--remote-debugging-pipe", "--enable-unsafe-extension-debugging", "about:blank"], { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
let call = 0, rest = "";
const calls = new Map();
chrome.stdio[4].on("data", (d) => { rest += d; const parts = rest.split("\0"); rest = parts.pop(); for (const p of parts) { const m = JSON.parse(p); if (m.id && calls.has(m.id)) { calls.get(m.id)(m); calls.delete(m.id); } } });
const cdp = (method, params = {}, sessionId) => new Promise((done, fail) => { const mine = ++call; calls.set(mine, (m) => (m.error ? fail(new Error(`${method}: ${m.error.message}`)) : done(m.result))); chrome.stdio[3].write(`${JSON.stringify({ id: mine, method, params, sessionId })}\0`); });

let failed = 0;
const check = (what, ok, seen) => { console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok ? "" : `: ${JSON.stringify(seen).slice(0, 700)}`}`); if (!ok) failed++; };
try {
    check("Chrome gives the extension its fixed id", (await cdp("Extensions.loadUnpacked", { path: extension })).id === "oajobddidgnhelmeelkilfcbpmjmllkl");
    const opened = await order({ do: "open", url: `http://${site}/`, goes: site, bar: true });
    check("opens a tab through the real host", opened.ok && opened.site === site && opened.title === "Shop", opened);
    const tab = opened.tab;
    const here = (o) => order({ tab, site, ...o });
    const target = (await cdp("Target.getTargets")).targetInfos.find((t) => t.url.startsWith(`http://${site}`));
    const { sessionId } = await cdp("Target.attachToTarget", { targetId: target.targetId, flatten: true });
    const page = async (expression) => (await cdp("Runtime.evaluate", { expression, returnByValue: true }, sessionId)).result.value;
    check("shows the bar", (await page("!!document.querySelector('blood-type-bar') && document.querySelector('blood-type-bar').shadowRoot === null")) === true);
    if (process.env.SHOT) writeFileSync(process.env.SHOT, Buffer.from((await cdp("Page.captureScreenshot", {}, sessionId)).data, "base64"));
    const tabs = await order({ do: "tabs" });
    check("lists only web pages", tabs.value.length === 1 && tabs.value[0].id === tab, tabs);
    const read = await here({ do: "read" });
    check("reads Markdown", read.value.text.startsWith("# Best *ramen*\n\nRead [more](") && read.value.text.includes("In the shadow") && !/HIDDEN|Frame|Blood Type|s3cret|4111/.test(read.value.text), read);
    const html = await here({ do: "read", format: "html" });
    check("HTML has no secrets, scripts or bar", /<h1>/.test(html.value.text) && !/s3cret|4111|<script|onclick|blood-type-bar/.test(html.value.text), html);
    const { text } = (await here({ do: "outline" })).value;
    const ref = (name) => new RegExp(`\\[(e\\d+)\\] [a-z]+ "${name}"`).exec(text)?.[1];
    check("outlines, with private fields closed", ref("Name") && (text.match(/private: only the user/g) || []).length === 2 && !/s3cret|4111/.test(text), text);
    await here({ do: "act", action: "type", ref: ref("Name"), text: "Ada" });
    check("types", (await page("document.forms[0].name.value")) === "Ada", await page("document.forms[0].elements[0].value"));
    await here({ do: "act", action: "type", ref: ref("Note"), text: "Hello" });
    check("types in rich text", (await page("document.querySelector('[contenteditable]').textContent")) === "Hello");
    check("clicks", (await here({ do: "act", action: "click", ref: ref("Show") })).title === "clicked");
    const judged = await order({ do: "find", tab, act: { action: "click", ref: ref("Continue") } });
    check("judges a posting form before it is used", judged.ok && judged.risk === "Continue" && judged.label === "Continue", judged);
    const sends = await here({ do: "act", action: "click", ref: ref("Continue") });
    check("doesn't post without a yes", !sends.ok && sends.risk === "Continue" && posts.length === 0, sends);
    const sent = await here({ do: "act", action: "click", ref: ref("Continue"), sure: "Continue", bar: true });
    check("posts after one", sent.ok && sent.url.endsWith("/sent") && posts.length === 1, [sent, posts]);
    check("keeps the bar on the site's next page", (await page("!!document.querySelector('blood-type-bar')")) === true);
    const gone = await order({ do: "go", tab, site, url: `http://127.0.0.1:${port}/`, goes: site });
    check("goes only where it was let", !gone.ok, gone);
    const away = /\[(e\d+)\] link "Away"/.exec((await here({ do: "outline" })).value.text)[1];
    const left = await here({ do: "act", action: "click", ref: away });
    check("tells the site it left for, and nothing of it", left.ok && left.site === `127.0.0.1:${port}` && !left.title && !left.url && heard.some((m) => m.type === "moved" && m.site === left.site), left);
    check("reads nothing there", !(await here({ do: "read" })).ok);
    await order({ do: "read", tab, site: `127.0.0.1:${port}`, bar: true });
    await page("document.querySelector('blood-type-bar').remove()");
    await new Promise((done) => setTimeout(done, 100));
    check("puts the bar back", (await page("!!document.querySelector('blood-type-bar')")) === true);
    queue.push({ type: "release", tab, site: `127.0.0.1:${port}` });
    flush();
    await new Promise((done) => setTimeout(done, 500));
    check("takes the bar away when nobody uses the tab", (await page("!!document.querySelector('blood-type-bar')")) === false);
    check("closes", (await order({ do: "close", tab, site: `127.0.0.1:${port}` })).ok);
    await cdp("Browser.close").catch(() => {});
    check("the host says goodbye with the browser", !!(await until((m) => m.type === "bye")));
} catch (e) { console.log("FAIL", e.message); failed++; }
chrome.kill();
await new Promise((done) => setTimeout(done, 500));
rmSync(dir, { recursive: true, force: true });
process.exit(failed ? 1 : 0);

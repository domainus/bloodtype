// Signing in: `OAuth` and `@raycast/utils`' services, over a pretend keychain, browser and web.
import { expect, test } from "bun:test";
import { build } from "../src/build";
import { extension, sample, type World } from "./harness";

/** The keychain and the browser's sign-in, over what `more` answers. */
function world(prefs: Record<string, string> = {}, more: (method: string, args: any[]) => any = () => null, signIn: any = { access_token: "at-1", refresh_token: "rt-1", expires_in: 3600 }) {
  const secrets: Record<string, string> = {};
  const answer = (method: string, args: any[]) => {
    if (method === "Preferences.GetSecret") return prefs[args[0].replace(/^(extension|command\.main)\./, "")] ?? null;
    if (method === "Secrets.Get") return secrets[args[0]] ?? null;
    if (method === "Secrets.Set") { secrets[args[0]] = args[1]; return null; }
    if (method === "Secrets.Delete") { delete secrets[args[0]]; return null; }
    if (method === "OAuth.SignIn") return signIn;
    return more(method, args);
  };
  return { secrets, prefs, world: { answer } as World };
}
const GITHUB = `import { List } from "@raycast/api"; import { getAccessToken, OAuthService, withAccessToken } from "@raycast/utils";
  const seen: any[] = []; const github = OAuthService.github({ scope: "repo", onAuthorize: (p) => { seen.push(p.type); } });
  export default withAccessToken(github)(function Main() { return <List><List.Item title={getAccessToken().token + " " + seen.join()} /></List>; });`;
const SPOTIFY = (body: string) => `import { OAuth, List } from "@raycast/api"; import { OAuthService, withAccessToken, getAccessToken } from "@raycast/utils";
  const client = new OAuth.PKCEClient({ redirectMethod: OAuth.RedirectMethod.Web, providerName: "Spotify", providerId: "spotify", description: "Connect" });
  const service = new OAuthService({ client, clientId: "raycasts-own", scope: "a b", authorizeUrl: "https://accounts.spotify.com/authorize", tokenUrl: "https://accounts.spotify.com/api/token", extraParameters: { show: "yes" } });
  ${body}`;

test("without a token the view says what to set, and where", async () => {
  const w = world(), p = await sample(GITHUB, w.world);
  const view = await p.render("main");
  expect(view.kind).toBe("detail");
  expect(view.markdown).toContain("Set GitHub Access Token in Settings → Extensions → Sample");
  expect(view.markdown).toContain("github.com/settings/tokens");
  expect(view.actions.map((a: any) => a.title)).toEqual(["Open Extension Settings", "Try Again"]);
  expect(p.contributions.prefs.find((x: any) => x.title === "GitHub Access Token")).toMatchObject({ id: "extension.bloodtype_github_token", kind: "secret" });
  // Set meanwhile: the same screen goes on.
  w.prefs.bloodtype_github_token = " ghp_1 ";
  expect(await p.hook("main", "onAction", "try-again", null, null)).toEqual({ reload: true });
  expect((await p.render("main")).items[0].title).toBe("ghp_1 personal");
  expect(p.called("OAuth.SignIn")).toEqual([]);
});

test("an extension's own token preference is used, as it is now", async () => {
  const source = GITHUB.replace("scope: \"repo\"", "scope: \"repo\", personalAccessToken: getPreferenceValues().pat").replace("{ List }", "{ getPreferenceValues, List }");
  const manifest = { preferences: [{ name: "pat", type: "password", title: "My Token" }] };
  const w = world(), p = await sample(source, w.world, { manifest });
  expect(p.contributions.prefs.map((x: any) => x.title)).toEqual(["My Token"]);
  expect((await p.render("main")).markdown).toContain("Set My Token in Settings");
  w.prefs.pat = "mine";
  await p.hook("main", "onAction", "try-again", null, null);
  expect((await p.render("main")).items[0].title).toBe("mine personal");
});

test("a client id signs in with the browser, once the user asks", async () => {
  const w = world({ bloodtype_spotify_client: "my-client" });
  const p = await sample(SPOTIFY(`export default withAccessToken(service)(() => <List><List.Item title={getAccessToken().token} /></List>);`), w.world);
  const view = await p.render("main");
  expect(view.actions[0].title).toBe("Sign In to Spotify");
  expect(p.called("OAuth.SignIn")).toEqual([]);
  await p.hook("main", "onAction", view.actions[0].id, null, null);
  expect(p.called("OAuth.SignIn")).toEqual([[{ provider: "spotify", clientId: "my-client", authorizeUrl: "https://accounts.spotify.com/authorize?show=yes", tokenUrl: "https://accounts.spotify.com/api/token", scopes: ["a", "b"] }]]);
  expect(p.called("OAuth.SignOut")).toEqual([["spotify"]]);
  expect((await p.render("main")).items[0].title).toBe("at-1");
  expect(JSON.parse(w.secrets["oauth:spotify"])).toMatchObject({ accessToken: "at-1", refreshToken: "rt-1", clientId: "my-client" });
  expect(JSON.stringify(p.store)).not.toContain("at-1");
});

test("tokens that ran out are renewed with the user's client id, once for two that ask", async () => {
  const w = world({ bloodtype_spotify_client: "my-client" }, (m) => (m === "Http.Fetch" ? { status: 200, headers: {}, body: '{"access_token":"at-2","expires_in":3600}' } : null));
  w.secrets["oauth:spotify"] = JSON.stringify({ accessToken: "at-1", refreshToken: "rt-1", expiresIn: 60, updatedAt: Date.now() - 120_000, clientId: "my-client", tokenUrl: "https://accounts.spotify.com/api/token" });
  const p = await sample(SPOTIFY(`export default async () => { const [a, b] = await Promise.all([service.authorize(), client.getTokens()]); console.log(JSON.stringify([a, b!.accessToken, b!.isExpired(), b!.refreshToken === undefined])); };`), w.world, { mode: "no-view" });
  await p.command("sample.main");
  expect(p.logs).toEqual(['["at-2","at-2",false,true]']);
  const sent = p.called("Http.Fetch");
  expect(sent.length).toBe(1);
  expect(sent[0][0]).toBe("https://accounts.spotify.com/api/token");
  expect(sent[0][1].body).toBe("grant_type=refresh_token&refresh_token=rt-1&client_id=my-client");
  expect(JSON.parse(w.secrets["oauth:spotify"])).toMatchObject({ accessToken: "at-2", refreshToken: "rt-1" });
});

test("a refused renewal signs out, and a busy service doesn't", async () => {
  const source = SPOTIFY(`export default async () => { await service.authorize(); };`);
  const old = JSON.stringify({ accessToken: "at-1", refreshToken: "rt-1", expiresIn: 60, updatedAt: 0, clientId: "c", tokenUrl: "https://accounts.spotify.com/api/token" });
  const attempt = async (status: number) => {
    const w = world({}, (m) => (m === "Http.Fetch" ? { status, headers: {}, body: "{}" } : null));
    w.secrets["oauth:spotify"] = old;
    const p = await sample(source, w.world, { mode: "no-view" });
    return { why: await p.command("sample.main").then(() => "", (e) => e.message), kept: w.secrets["oauth:spotify"] };
  };
  expect(await attempt(400)).toEqual({ why: expect.stringContaining("Set Spotify Client ID in Settings"), kept: undefined as any });
  expect(await attempt(503)).toEqual({ why: expect.stringContaining("couldn't renew the sign-in (503)"), kept: old });
});

test("a background run never opens the browser", async () => {
  const w = world({ bloodtype_spotify_client: "my-client" });
  const p = await sample(SPOTIFY(`export default withAccessToken(service)(async () => {});`), w.world, { mode: "no-view", command: { interval: "1h" } });
  await expect(p.invoke({ kind: "task", id: "main" }, {})).rejects.toThrow("Sign in to Spotify first");
  expect(p.called("OAuth.SignIn")).toEqual([]);
  await p.command("sample.main");
  expect(p.called("OAuth.SignIn").length).toBe(1);
});

// The flow Raycast's documentation shows, without its utils.
const PKCE = `import { OAuth } from "@raycast/api";
  const client = new OAuth.PKCEClient({ redirectMethod: OAuth.RedirectMethod.Web, providerName: "Acme", description: "d" });
  export default async () => {
    const kept = await client.getTokens();
    if (kept) { console.log("kept " + kept.accessToken); return; }
    const request = await client.authorizationRequest({ endpoint: "https://acme.example/oauth/authorize", clientId: "raycasts-own", scope: "x" });
    const { authorizationCode } = await client.authorize(request);
    const body = new URLSearchParams({ client_id: "raycasts-own", code: authorizationCode, code_verifier: request.codeVerifier, grant_type: "authorization_code", redirect_uri: request.redirectURI });
    const tokenUrl = "https://acme.example/oauth/token";
    const tokens = await (await fetch(tokenUrl, { method: "POST", body })).json();
    await client.setTokens(tokens);
    console.log(tokens.access_token + " " + (tokens.refresh_token === undefined));
  };`;

test.each(["sandbox", "bun"] as const)("PKCEClient by hand: the extension's own exchange never leaves (%s)", async (way) => {
  const w = world({ bloodtype_acme_client: "my-client" }), p = await sample(PKCE, w.world, { mode: "no-view", way });
  await p.command("sample.main");
  await p.command("sample.main");
  expect(p.logs).toEqual(["at-1 true", "kept at-1"]);
  expect(p.called("Http.Fetch")).toEqual([]);
  expect(p.called("OAuth.SignIn")[0][0]).toMatchObject({ clientId: "my-client", authorizeUrl: "https://acme.example/oauth/authorize", tokenUrl: "https://acme.example/oauth/token" });
  expect(JSON.parse(w.secrets["oauth:Acme"]).refreshToken).toBe("rt-1");
});

test("a build adds what each service takes, and never Raycast's servers", async () => {
  const made = async (source: string) => build(extension({ commands: [{ name: "main", title: "Main", mode: "no-view" }] }, { "src/main.ts": source + "\nexport default () => {};" }));
  const proxied = await made(PKCE.replace(/export default[\s\S]*/, "").replace("Acme", "Notion") + `export const s = { authorizeUrl: "https://notion.oauth.raycast.com/authorize", tokenUrl: "https://notion.oauth.raycast.com/token" }; fetch("https://notion.oauth.raycast.com/x");`);
  expect(proxied.extension.config.preferences.map((p) => p.title)).toEqual(["Notion Access Token"]);
  expect(proxied.permissions).toEqual(["bloodtype", "net:api.notion.com"]);
  expect(proxied.diagnostics[0].message).toContain("It signs in to Notion");
  const google = await made(`import { OAuthService } from "@raycast/utils"; export const g = OAuthService.google({ clientId: "x", scope: "y" });`);
  expect(google.extension.config.preferences.map((p) => p.title)).toEqual(["Google Client ID"]);
  expect(google.permissions).toContain("oauth");
  const jira = await made(`import { OAuthService } from "@raycast/utils"; export const j = OAuthService.jira({ clientId: "x", scope: "y" });`);
  expect(jira.extension.config.preferences).toEqual([]);
  expect(jira.extension.config.signIns![0].how).toContain("belongs to Raycast");
});

test("requests to Raycast's sign-in servers fail, and Linear gets its keys bare", async () => {
  const p = await sample(`export default async () => {
      await fetch("https://jira.oauth.raycast.com/token", { method: "POST" }).catch((e) => console.log(e.message));
      for (const key of ["lin_api_x", "lin_oauth_x"]) await fetch("https://api.linear.app/graphql", { headers: { Authorization: "Bearer " + key } });
    };`, { answer: (m) => (m === "Http.Fetch" ? { status: 200, headers: {}, body: "" } : null) }, { mode: "no-view" });
  await p.command("sample.main");
  expect(p.logs[0]).toContain("Raycast's servers");
  expect(p.called("Http.Fetch").map((a) => a[1].headers.Authorization)).toEqual(["lin_api_x", "Bearer lin_oauth_x"]);
});

test("outside the sandbox Bun sends what a sign-in doesn't change", async () => {
  const seen: any[] = [], server = Bun.serve({ port: 0, fetch(r) { seen.push(r.headers.get("authorization")); return new Response("ok"); } });
  // Only the address differs from Linear's, so nothing here reaches it.
  const { linearKey } = await import("../runtime/exchanges");
  expect(["lin_api_x", "lin_oauth_x"].map((k) => linearKey("https://api.linear.app/graphql", "Bearer " + k))).toEqual(["lin_api_x", "Bearer lin_oauth_x"]);
  const p = await sample(`export default async () => {
      await fetch("https://jira.oauth.raycast.com/token", { method: "POST" }).catch((e) => console.log(e.message));
      console.log(await (await fetch("${server.url}", { headers: { Authorization: "Bearer lin_api_x" } })).text());
    };`, {}, { mode: "no-view", way: "bun" });
  await p.command("sample.main");
  server.stop(true);
  expect(p.logs[0]).toContain("Raycast's servers");
  expect([p.logs[1], seen]).toEqual(["ok", ["Bearer lin_api_x"]]);
});

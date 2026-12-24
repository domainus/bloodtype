// `OAuth` of `@raycast/api`. Raycast's client ids, its proxy and its redirect page aren't used:
// a sign-in is a personal token from the preferences, or the user's own client id and
// Blood Type's `OAuth.SignIn`, which does the whole exchange and comes back to this computer.
import * as host from "./host";
import { exchanges, fetch } from "./fetch";
import { isRaycasts, slug, type SignIn } from "./providers";

declare const URLSearchParams: any, URL: any;

/** What is kept in the keychain. `clientId` and `tokenUrl` are there when the sign-in was ours to renew. */
interface Kept { accessToken: string; refreshToken?: string; idToken?: string; expiresIn?: number; scope?: string; updatedAt: number; clientId?: string; tokenUrl?: string }

export const RedirectMethod = { Web: "web", App: "app", AppURI: "appURI", ClientIdMetadataDocument: "clientIdMetadataDocument" };

export class TokenSet {
  accessToken: string;
  refreshToken?: string;
  idToken?: string;
  expiresIn?: number;
  scope?: string;
  updatedAt: Date;
  constructor(t: any) {
    this.accessToken = t.accessToken;
    this.refreshToken = t.refreshToken;
    this.idToken = t.idToken;
    this.expiresIn = t.expiresIn;
    this.scope = t.scope;
    this.updatedAt = new Date(t.updatedAt === undefined ? Date.now() : t.updatedAt);
  }
  isExpired(): boolean { return expired(this.expiresIn, this.updatedAt.getTime()); }
}
/** Ten seconds early, so a request that starts now still gets through. */
function expired(expiresIn: any, since: number): boolean { return typeof expiresIn === "number" && Date.now() > since + (expiresIn - 10) * 1000; }

/** A sign-in that can't happen by itself. `ready` says the browser can be opened for it. */
export class SignInNeeded extends Error {
  ready: boolean;
  provider: string;
  constructor(provider: string, how: string, ready: boolean) {
    super(ready ? `Sign in to ${provider} first: open one of ${host.config.title}'s commands` : `Sign in to ${provider} first. ${how}`);
    this.name = "SignInNeeded";
    this.provider = provider;
    this.ready = ready;
  }
}

let quiet = false;
/** Runs `work`, in which a sign-in fails rather than open the browser unasked. */
export async function quietly(work: () => any): Promise<any> {
  quiet = true;
  try { return await work(); } finally { quiet = false; }
}

/** What the build found out about this client's provider. */
function known(client: PKCEClient): SignIn | undefined {
  const all = host.config.signIns || [], id = slug(client.providerId), name = slug(client.providerName);
  return all.find((s) => s.id === id) || all.find((s) => s.id === name) || (all.length === 1 ? all[0] : undefined);
}

/** A personal token from the preferences as they are now: a module may have read them long ago. */
export async function personalToken(client: PKCEClient | undefined): Promise<string | undefined> {
  const signIn = client && known(client);
  if (!signIn) return undefined;
  await host.loadSecrets();
  const prefs = host.preferences();
  const token = (signIn.own && prefs[signIn.own]) || (signIn.token && prefs[signIn.token]);
  return token ? String(token).trim() : undefined;
}

// ---- the keychain

const at = (client: PKCEClient): string => "oauth:" + (client.providerId || "default");
async function read(client: PKCEClient): Promise<Kept | undefined> {
  const text = await host.call("Secrets", "Get", at(client));
  return text ? JSON.parse(text) : undefined;
}
function save(client: PKCEClient, kept: Kept): Promise<void> { return host.call("Secrets", "Set", at(client), JSON.stringify(kept)); }

/** A token endpoint's answer, or the options `setTokens` takes. */
function toKept(t: any): Kept {
  const pick = (a: any, b: any) => (a === undefined || a === null ? (b === null ? undefined : b) : a);
  const seconds = pick(t.accessToken === undefined ? t.expires_in : t.expiresIn, undefined);
  return {
    accessToken: String(pick(t.accessToken, t.access_token)), refreshToken: pick(t.refreshToken, t.refresh_token), idToken: pick(t.idToken, t.id_token),
    expiresIn: seconds === undefined ? undefined : Number(seconds), scope: pick(t.scope, undefined), updatedAt: Date.now(),
  };
}

/** Commands share one plugin, and some services take each refresh token once. */
const renewing = new Map<string, Promise<Kept | undefined>>();

/** The tokens kept, renewed if they ran out. None when they can't be: the user signs in again. */
async function current(client: PKCEClient): Promise<Kept | undefined> {
  const kept = await read(client);
  if (!kept || !kept.clientId || !expired(kept.expiresIn, kept.updatedAt)) return kept;
  if (!kept.refreshToken) return undefined;
  const key = at(client);
  let work = renewing.get(key);
  if (!work) {
    work = renew(client, kept).finally(() => { renewing.delete(key); });
    renewing.set(key, work);
  }
  return work;
}

async function renew(client: PKCEClient, old: Kept): Promise<Kept | undefined> {
  const body = new URLSearchParams({ grant_type: "refresh_token", refresh_token: old.refreshToken, client_id: old.clientId });
  const r = await fetch(old.tokenUrl, { method: "POST", body: body.toString(), headers: { "content-type": "application/x-www-form-urlencoded", accept: "application/json" } });
  if (r.status === 400 || r.status === 401) { // The service took the sign-in back.
    await client.removeTokens();
    return undefined;
  }
  if (!r.ok) throw new Error(`${client.providerName} couldn't renew the sign-in (${r.status}). Try again later.`);
  const next = toKept(await r.json());
  const kept = Object.assign({}, old, next, { refreshToken: next.refreshToken || old.refreshToken, idToken: next.idToken || old.idToken, scope: next.scope || old.scope });
  await save(client, kept);
  return kept;
}

// ---- signing in

export interface Flow { authorizeUrl?: string; tokenUrl?: string; scope?: string; extraParameters?: Record<string, string>; parse?: (raw: any) => any }

/** Opens the provider's page with the user's own client id, and keeps the tokens it answers. */
export async function signIn(client: PKCEClient, flow: Flow): Promise<Kept> {
  const about = known(client);
  await host.loadSecrets();
  const clientId = about && about.client ? String(host.preferences()[about.client] || "").trim() : "";
  const usable = (url?: string) => (url && !isRaycasts(url) ? url : undefined);
  const authorizeUrl = (about && about.authorizeUrl) || usable(flow.authorizeUrl), tokenUrl = (about && about.tokenUrl) || usable(flow.tokenUrl);
  if (!clientId || !authorizeUrl || !tokenUrl) throw new SignInNeeded(client.providerName, about ? about.how : "It signs in through Raycast, which Blood Type can't do.", false);
  if (quiet || host.launchType === "background") throw new SignInNeeded(client.providerName, "", true);
  const extra = new URLSearchParams(flow.extraParameters || {}).toString();
  const provider = slug(client.providerId);
  let raw: any;
  try {
    raw = await host.call("OAuth", "SignIn", {
      provider, clientId, tokenUrl, authorizeUrl: extra ? authorizeUrl + (authorizeUrl.includes("?") ? "&" : "?") + extra : authorizeUrl,
      scopes: (flow.scope || "").split(/\s+/).filter(Boolean),
    });
  } finally {
    // Blood Type keeps the answer too, and would give the same one next time.
    await host.call("OAuth", "SignOut", provider);
  }
  const answer = flow.parse ? flow.parse(raw) : raw;
  if (!answer || !answer.access_token) throw new Error(`${client.providerName} answered without a token${raw && raw.error ? ": " + (raw.error_description || raw.error) : ""}`);
  const kept = Object.assign(toKept(answer), { clientId, tokenUrl });
  await save(client, kept);
  return kept;
}

export class PKCEClient {
  redirectMethod: string;
  providerName: string;
  providerId: string;
  providerIcon: any;
  description?: string;
  constructor(options: any) {
    this.redirectMethod = options.redirectMethod;
    this.providerName = options.providerName;
    this.providerId = options.providerId || options.providerName;
    this.providerIcon = options.providerIcon;
    this.description = options.description;
  }

  async authorizationRequest(options: any): Promise<any> {
    const state = "bloodtype-" + Date.now().toString(36), { endpoint, clientId, scope, extraParameters } = options;
    return {
      endpoint, clientId, scope, extraParameters, state, codeVerifier: state, codeChallenge: state, redirectURI: "http://127.0.0.1/callback",
      toURL: () => endpoint + (endpoint.includes("?") ? "&" : "?") + new URLSearchParams(Object.assign({ client_id: clientId, response_type: "code", scope, state }, extraParameters)).toString(),
    };
  }

  /**
   * Signs in. The extension goes on to swap the code for tokens at an address of its own: that
   * request never leaves (fetch.ts answers it), since the tokens are here already.
   */
  async authorize(request: any): Promise<{ authorizationCode: string }> {
    const personal = await personalToken(this);
    let kept: any = personal ? { accessToken: personal } : null;
    if (!kept) {
      const url = request.url ? new URL(request.url) : null;
      kept = await signIn(this, url ? { authorizeUrl: url.origin + url.pathname, scope: url.searchParams.get("scope") || "" } : { authorizeUrl: request.endpoint, scope: request.scope, extraParameters: request.extraParameters });
    }
    const code = "bloodtype-code-" + Date.now().toString(36) + "-" + exchanges.size;
    exchanges.set(code, { access_token: kept.accessToken, token_type: "Bearer", expires_in: kept.expiresIn, scope: kept.scope, id_token: kept.idToken });
    return { authorizationCode: code };
  }

  async setTokens(given: any): Promise<void> {
    const next = toKept(given), old = await read(this);
    // The extension never saw the refresh token of a sign-in of ours.
    const ours = old && old.clientId && old.accessToken === next.accessToken;
    await save(this, ours ? Object.assign({}, next, { refreshToken: old.refreshToken, clientId: old.clientId, tokenUrl: old.tokenUrl }) : next);
  }

  /** An extension would renew tokens with its own client id, so ours come renewed and without the means to. */
  async getTokens(): Promise<TokenSet | undefined> {
    const personal = await personalToken(this);
    if (personal) return new TokenSet({ accessToken: personal });
    const kept = await current(this);
    return kept && new TokenSet(kept.clientId ? Object.assign({}, kept, { refreshToken: undefined }) : kept);
  }

  async removeTokens(): Promise<void> { await host.call("Secrets", "Delete", at(this)); }
}

export const OAuth = { PKCEClient, TokenSet, RedirectMethod };

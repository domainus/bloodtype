// `OAuthService`, `withAccessToken` and `getAccessToken` of `@raycast/utils`.
import { component, createElement, useEffect, useState } from "./react";
import * as host from "./host";
import * as screens from "./screens";
import { personalToken, PKCEClient, quietly, signIn } from "./oauth";
import { PROVIDERS } from "./providers";

const same = (v: any) => v;

/** `OAuthService.github(options)`: the client and the endpoints filled in. */
const service = (id: string) => (o: any): OAuthService => {
  const { name, flow } = PROVIDERS[id];
  return new OAuthService(Object.assign({}, o, {
    client: new PKCEClient({ redirectMethod: "web", providerName: o.providerName || name, providerId: o.providerId || id, description: o.description }),
    clientId: o.clientId || "", authorizeUrl: o.authorizeUrl || (flow ? flow.authorizeUrl : ""), tokenUrl: o.tokenUrl || (flow ? flow.tokenUrl : ""),
  }));
};

export class OAuthService {
  static asana = service("asana");
  static github = service("github");
  static google = service("google");
  static jira = service("jira");
  static linear = service("linear");
  static slack = service("slack");
  static zoom = service("zoom");
  // Raycast has none for these three.
  static notion = service("notion");
  static spotify = service("spotify");
  static todoist = service("todoist");

  client: any;
  clientId: string;
  scope: string;
  authorizeUrl: string;
  tokenUrl: string;
  refreshTokenUrl?: string;
  extraParameters?: Record<string, string>;
  bodyEncoding?: string;
  personalAccessToken?: string;
  onAuthorize?: (params: any) => any;
  tokenResponseParser: (raw: any) => any;
  tokenRefreshResponseParser: (raw: any) => any;
  constructor(o: any) {
    this.client = o.client;
    this.clientId = o.clientId;
    this.scope = Array.isArray(o.scope) ? o.scope.join(" ") : o.scope || "";
    this.authorizeUrl = o.authorizeUrl;
    this.tokenUrl = o.tokenUrl;
    this.refreshTokenUrl = o.refreshTokenUrl;
    this.extraParameters = o.extraParameters;
    this.bodyEncoding = o.bodyEncoding;
    this.personalAccessToken = o.personalAccessToken;
    this.onAuthorize = o.onAuthorize;
    this.tokenResponseParser = o.tokenResponseParser || same;
    this.tokenRefreshResponseParser = o.tokenRefreshResponseParser || same;
    this.authorize = this.authorize.bind(this);
  }

  /** The token to use: the personal one, the one kept, or that of a new sign-in. */
  async authorize(): Promise<string> {
    if (this.personalAccessToken) return this.personalAccessToken;
    const kept = await this.client.getTokens();
    if (kept && !kept.isExpired()) return kept.accessToken;
    return (await signIn(this.client, { authorizeUrl: this.authorizeUrl, tokenUrl: this.tokenUrl, scope: this.scope, extraParameters: this.extraParameters, parse: this.tokenResponseParser })).accessToken;
  }
}

let access: { token: string; type: "oauth" | "personal" } | null = null;

export function getAccessToken(): { token: string; type: "oauth" | "personal" } {
  if (!access) throw new Error("getAccessToken must be used inside withAccessToken");
  return access;
}

async function authorize(options: any): Promise<void> {
  const personal = options.personalAccessToken || (await personalToken(options.client));
  const token = personal || (await options.authorize());
  const kept = personal || !options.client ? undefined : await options.client.getTokens();
  access = { token, type: personal ? "personal" : "oauth" };
  if (options.onAuthorize) await options.onAuthorize({ token, type: access.type, idToken: kept && kept.idToken });
}

/** Wraps a view's component or a no-view command's function: both get here as a plain function. */
export function withAccessToken(options: any): (inner: any) => any {
  return (inner) => function WithAccessToken(props: any): any {
    if (screens.drawing) return createElement(Gate, { options, inner, given: props });
    return authorize(options).then(() => inner(props));
  };
}

const Detail = component("Detail"), Panel = component("ActionPanel"), Action = component("Action");

/** Shows `inner` once there is a token, and until then how to get one. */
function Gate({ options, inner, given }: any): any {
  const [now, set] = useState({ step: "checking", error: null });
  const check = (work: () => any) => work().then(() => set({ step: "in", error: null }), (error: any) => set({ step: "out", error }));
  useEffect(() => { check(() => quietly(() => authorize(options))); }, []);
  if (now.step === "in") return createElement(inner, given);
  if (now.step === "checking") return null;
  const e: any = now.error, name = (options.client && options.client.providerName) || (e && e.provider) || host.config.title;
  if (now.step === "waiting") return createElement(Detail, { markdown: `# Sign In to ${name}\n\nFinish in your browser, then come back here.` });
  const settings = createElement(Action, { title: "Open Extension Settings", icon: "raycast-icon:settings", onAction: () => host.call("BloodType", "Run", "settings.open", { tab: "extensions" }) });
  const again = createElement(Action, { title: "Try Again", icon: "raycast-icon:rotate-cw", onAction: () => check(() => quietly(() => authorize(options))) });
  const browser = createElement(Action, {
    title: `Sign In to ${name}`, icon: "raycast-icon:log-in",
    onAction: () => {
      set({ step: "waiting", error: null });
      check(() => authorize(options)); // Takes as long as the user does, so the action doesn't wait for it.
    },
  });
  const ready = e.name === "SignInNeeded" && e.ready;
  return createElement(Detail, {
    markdown: `# Sign In to ${name}\n\n${ready ? `Your browser opens ${name}'s own page. Blood Type keeps the sign-in in the system's keychain.` : host.describe(e)}`,
    actions: createElement(Panel, null, ready ? browser : settings, ready ? settings : again),
  });
}

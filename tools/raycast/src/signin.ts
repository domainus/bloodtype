// Finds the services an extension signs in to, and adds the preferences that stand in for
// Raycast's own sign-in: a personal token, or the user's own client id (runtime/oauth.ts).
import type { Pref } from "../runtime/host";
import { isRaycasts, PROVIDERS, providerOf, slug, type SignIn } from "../runtime/providers";

export interface Found { signIns: SignIn[]; preferences: Pref[]; permissions: string[]; warnings: string[] }

const secret = (name: string, title: string, description: string): Pref => ({ name, id: "extension." + name, type: "password", title, required: false, default: undefined, data: [], description } as Pref);

/** The clients a source makes: `OAuthService.github(…)`, and `providerName`/`providerId` of a `PKCEClient`. */
function clientsIn(source: string): { id: string; name: string }[] {
  const out = new Map<string, string>();
  for (const m of source.matchAll(/\bOAuthService\.([a-z]\w*)\s*\(/g)) if (PROVIDERS[m[1]]) out.set(m[1], PROVIDERS[m[1]].name);
  if (/\bPKCEClient\b/.test(source)) {
    for (const m of source.matchAll(/\bproviderName\s*:\s*(["'`])([^"'`$]+)\1/g)) {
      // Its id stands within the same object, on either side.
      const near = source.slice(Math.max(0, m.index! - 200), m.index! + 300), id = /\bproviderId\s*:\s*(["'`])([^"'`$]+)\1/.exec(near);
      out.set(slug(id ? id[2] : m[2]), m[2]);
    }
  }
  return [...out].map(([id, name]) => ({ id, name }));
}

/** The first address the source gives one of these names, unless it is Raycast's proxy. */
function addressIn(source: string, names: string): string | undefined {
  return [...source.matchAll(new RegExp(`\\b(?:${names})\\s*[:=]\\s*["'\`](https://[^"'\`$\\s]+)["'\`]`, "gi"))].map((m) => m[1]).find((url) => !isRaycasts(url));
}

export function findSignIns(sources: string[], title: string, preferences: Pref[]): Found {
  const found: Found = { signIns: [], preferences: [], permissions: [], warnings: [] };
  const source = sources.join("\n"), where = `Settings → Extensions → ${title}`;
  const own = /\bpersonalAccessToken\b/.test(source) ? preferences.find((p) => p.type === "password") : undefined;
  const permissions = new Set<string>();
  for (const { id, name } of clientsIn(source)) {
    const key = providerOf(id) || id, provider = PROVIDERS[key];
    const flow = provider ? provider.flow : { authorizeUrl: addressIn(source, "authorizeUrl|authorizationUrl|endpoint")!, tokenUrl: addressIn(source, "tokenUrl|tokenEndpoint")!, about: "Register an app with it, with the redirect address http://127.0.0.1/callback on any port." };
    const signIn: SignIn = { id, name, how: "" };
    const label = provider ? provider.name : name, how: string[] = [];
    const add = (pref: Pref) => { if (!found.preferences.some((p) => p.name === pref.name)) found.preferences.push(pref); return pref; };
    if (own) {
      signIn.own = own.name;
      how.push(`Set ${own.title} in ${where}.${provider && provider.token ? " " + provider.token : ""}`);
    } else if (provider ? provider.token : true) {
      const about = provider ? provider.token! : `A personal token, if ${label} gives them.`;
      signIn.token = add(secret(`bloodtype_${key}_token`, `${label} Access Token`, about)).name;
      how.push(`Set ${label} Access Token in ${where}. ${about}`);
    }
    if (flow && flow.authorizeUrl && flow.tokenUrl) {
      signIn.client = add(secret(`bloodtype_${key}_client`, `${label} Client ID`, `To sign in with your browser. ${flow.about}`)).name;
      signIn.authorizeUrl = flow.authorizeUrl;
      signIn.tokenUrl = flow.tokenUrl;
      how.push(`${how.length ? "Or set" : "Set"} ${label} Client ID in ${how.length ? "the same place" : where}. ${flow.about}`);
      permissions.add("oauth").add("net:" + new URL(flow.tokenUrl).hostname);
    }
    if (!how.length) {
      const others = preferences.filter((p) => p.type === "password").map((p) => p.title);
      how.push(others.length ? `Its browser sign-in belongs to Raycast. Set ${others.join(", ")} in ${where} instead.` : `Its browser sign-in belongs to Raycast, and ${label} has no other that Blood Type can use.`);
    }
    signIn.how = how.join("\n\n");
    found.signIns.push(signIn);
    found.warnings.push(`It signs in to ${name}, which needs setting up: ${how.join(" ")}`);
    for (const host of provider ? provider.hosts : []) permissions.add("net:" + host);
    permissions.add("bloodtype"); // Its screen opens Settings.
  }
  found.permissions = [...permissions];
  return found;
}

/** What the parts of the API that need a permission the source doesn't name otherwise are for. */
const USES: [string, RegExp][] = [
  ["process", /\b(useSQL|executeSQL)\b/], ["accessibility", /\bWindowManagement\b/], ["bloodtype", /\buseAI\b|\bAI\s*\.\s*ask\b|\braycast:\/\/|\bcreate(Extension)?Deeplink\b/],
];
export function permissionsUsed(sources: string[]): string[] { return USES.filter(([, use]) => sources.some((s) => use.test(s))).map(([name]) => name); }

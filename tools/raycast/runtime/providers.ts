// The services extensions sign in to, and what each one takes instead of Raycast's own sign-in.
// The build (src/signin.ts) makes preferences of it; oauth.ts reads the endpoints.

export interface Provider {
  name: string;
  /** Where a personal token its API accepts is made. */
  token?: string;
  /**
   * A sign-in without a client secret that comes back to any port of this computer, which is what
   * `OAuth.SignIn` does. GitHub, Slack, Notion, Asana and Jira ask for a secret or a fixed address.
   */
  flow?: { authorizeUrl: string; tokenUrl: string; about: string };
  /** Where its API is: usually named only in the npm package that calls it. */
  hosts: string[];
}

/** The address to register with a provider. The port changes with each sign-in. */
export const REDIRECT = "http://127.0.0.1:8000/callback";

export const PROVIDERS: Record<string, Provider> = {
  github: { name: "GitHub", token: "Create one at github.com/settings/tokens, with the scopes you want it to have.", hosts: ["api.github.com"] },
  linear: { name: "Linear", token: "Create a personal API key at linear.app/settings/account/security.", hosts: ["api.linear.app"] },
  notion: { name: "Notion", token: "Create an internal integration at notion.so/my-integrations, copy its secret, and connect your pages to it.", hosts: ["api.notion.com"] },
  slack: { name: "Slack", token: "Create an app at api.slack.com/apps, give it user token scopes, install it, and copy the User OAuth Token (xoxp-…).", hosts: ["slack.com"] },
  asana: { name: "Asana", token: "Create a personal access token at app.asana.com/0/my-apps.", hosts: ["app.asana.com"] },
  todoist: { name: "Todoist", token: "Copy the API token from Todoist's Settings → Integrations → Developer.", hosts: ["api.todoist.com"] },
  spotify: {
    name: "Spotify", hosts: ["api.spotify.com"],
    flow: { authorizeUrl: "https://accounts.spotify.com/authorize", tokenUrl: "https://accounts.spotify.com/api/token", about: `Create an app at developer.spotify.com/dashboard, with the redirect URI ${REDIRECT}.` },
  },
  google: {
    name: "Google", hosts: ["www.googleapis.com", "people.googleapis.com"],
    flow: { authorizeUrl: "https://accounts.google.com/o/oauth2/v2/auth", tokenUrl: "https://oauth2.googleapis.com/token", about: "Create an OAuth client of the type Desktop app at console.cloud.google.com, and turn on the APIs the extension uses." },
  },
  zoom: {
    name: "Zoom", hosts: ["api.zoom.us"],
    flow: { authorizeUrl: "https://zoom.us/oauth/authorize", tokenUrl: "https://zoom.us/oauth/token", about: `Create a user-managed app at marketplace.zoom.us, with the redirect URL ${REDIRECT}, and copy its public client ID.` },
  },
  jira: { name: "Jira", hosts: ["api.atlassian.com"] },
};

/** `google-directory` is Google too. */
export function providerOf(id: string): string | undefined { return Object.keys(PROVIDERS).find((k) => id === k || id.startsWith(k + "-")); }

export function slug(name: string): string { return name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, ""); }

/** Raycast's own sign-in servers and redirect page. They are Raycast's, so nothing here talks to them. */
export function isRaycasts(url: string): boolean { return /^https?:\/\/([^/]+\.)?oauth(-proxy)?\.raycast\.com(\/|$)|^https?:\/\/(www\.)?raycast\.com\/redirect/i.test(url); }

/** One service an extension signs in to, with the names of the preferences that make it possible. */
export interface SignIn {
  id: string;
  name: string;
  /** The preference the build added for a personal token. */
  token?: string;
  /** The preference the build added for the user's own client id, and where to sign in with it. */
  client?: string;
  authorizeUrl?: string;
  tokenUrl?: string;
  /** The extension's own preference for a personal token. */
  own?: string;
  /** What to do, for the screen that says a sign-in is missing. */
  how: string;
}

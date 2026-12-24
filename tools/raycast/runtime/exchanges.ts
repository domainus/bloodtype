// What a sign-in changes about requests, whoever sends them: Blood Type's Http service in the
// sandbox (fetch.ts), Bun's own `fetch` outside of it (bun/globals.ts).
import { isRaycasts } from "./providers";

/** The tokens of sign-ins oauth.ts has done, by the code the extension was given for each. */
export const exchanges = new Map<string, any>();

/** What a request gets without being sent, as JSON: the tokens it wants to swap a code for. */
export function answered(url: string, body: any): string | undefined {
  const sent = typeof body === "string" ? body : "";
  for (const [code, tokens] of Array.from(exchanges)) {
    if (!sent.includes(code) && !url.includes(code)) continue;
    exchanges.delete(code);
    return JSON.stringify(tokens);
  }
  if (isRaycasts(url)) throw new Error("This part of the extension signs in through Raycast's servers, which Blood Type doesn't use.");
  return undefined;
}

/** Linear wants its personal keys without the "Bearer" that an extension puts before a token. */
export const linearKey = (url: string, authorization: string): string =>
  /^https:\/\/api\.linear\.app\//.test(url) ? authorization.replace(/^Bearer (?=lin_api_)/i, "") : authorization;

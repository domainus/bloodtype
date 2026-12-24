// Stands in for a name of `@raycast/api` or `@raycast/utils` that isn't here, so that the commands
// that don't use it still work. build.ts appends one for each name an extension imports.

/** `members` are the names the source reads from it (`Missing.member`): each of them fails the same way. */
export function unsupported(name: string, members: string[]): any {
  const fails = (): any => () => { throw new Error(`"${name}" of Raycast isn't in Blood Type, so this part of the extension doesn't work`); };
  // A function each: Psychoscript refuses one that holds itself.
  const all = fails();
  for (const m of members) if (m !== "name" && m !== "length" && m !== "prototype") all[m] = fails();
  return all;
}

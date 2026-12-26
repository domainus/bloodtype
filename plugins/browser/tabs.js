// Open tabs, on macOS: JavaScript for Automation asks each running browser that has a dictionary
// (Safari and the Chromium ones; Firefox and its kin have none). The scripts are fixed, and what
// they need comes as arguments.

/** Prints every tab as JSON. Arguments: the family, the app's name. */
const LIST = `function run(argv) {
  const safari = argv[0] === "safari", app = Application(argv[1]), out = [];
  if (!app.running()) return "[]";
  const windows = app.windows();
  for (let w = 0; w < windows.length; w++) {
    try {
      const tabs = windows[w].tabs, urls = tabs.url(), titles = safari ? tabs.name() : tabs.title(), id = windows[w].id();
      for (let t = 0; t < urls.length; t++) if (urls[t]) out.push({ window: String(id), index: t, title: titles[t] || "", url: urls[t] });
    } catch (e) {}
  }
  return JSON.stringify(out);
}`;

/** Brings a tab forward. Arguments: the family, the app's name, the window's id, the tab's place, its address. */
const FOCUS = `function run(argv) {
  const safari = argv[0] === "safari", app = Application(argv[1]), windows = app.windows();
  let found = null;
  for (let w = 0; w < windows.length && !found; w++) {
    try {
      if (String(windows[w].id()) !== argv[2]) continue;
      const urls = windows[w].tabs.url(), at = urls[Number(argv[3])] === argv[4] ? Number(argv[3]) : urls.indexOf(argv[4]);
      if (at >= 0) found = [windows[w], at];
    } catch (e) {}
  }
  if (!found) return "gone";
  if (safari) found[0].currentTab = found[0].tabs[found[1]];
  // Its windows' order can't be set.
  else if (argv[1] === "Ardia") { app.focus(found[0].tabs[found[1]]); app.activate(); return "ok"; }
  else if (argv[1] === "Arc") found[0].tabs[found[1]].select();
  else found[0].activeTabIndex = found[1] + 1;
  found[0].index = 1;
  app.activate();
  return "ok";
}`;

/** @param {string} script @param {string[]} args */
function command(script, args) {
    return ["-l", "JavaScript", "-e", script, ...args];
}

/** What osascript's refusal means, for the user. @param {string} stderr @param {string} name */
function refusal(stderr, name) {
    if (/-1743|not authori[sz]ed/i.test(stderr)) return `Allow Blood Type to control ${name} in System Settings → Privacy & Security → Automation`;
    return `${name} didn't answer`;
}

module.exports = { LIST, FOCUS, command, refusal };

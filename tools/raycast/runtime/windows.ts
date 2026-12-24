// `WindowManagement` over Blood Type's `Windows`. A display is one desktop here: neither macOS nor
// Wayland tells an app about the others.
import { call } from "./host";

const DesktopType = { User: "User", FullScreen: "FullScreen" };

/** The three parts `Windows` finds a window by, as the one string Raycast has. */
const idOf = (w: any): string => [w.pid, w.index, w.id === undefined || w.id === null ? "" : w.id].join(":");
function refOf(id: string): any {
  const [pid, index, number] = String(id).split(":").map((n) => (n ? Number(n) : undefined));
  return { pid, index, id: number };
}

const middle = (f: any) => ({ x: f.x + f.w / 2, y: f.y + f.h / 2 });
/** The display a window's middle is on, or the first. */
function screenOf(frame: any, screens: any[]): any {
  const m = middle(frame);
  return screens.find(({ frame: s }) => m.x >= s.x && m.x < s.x + s.w && m.y >= s.y && m.y < s.y + s.h) || screens[0];
}

function toWindow(w: any, screens: any[], apps: any[], active: any): any {
  const screen = screenOf(w.frame, screens), app = apps.find((a) => a.pid === w.pid);
  return {
    id: idOf(w), active: !!active && idOf(active) === idOf(w), desktopId: screen ? String(screen.id) : "", positionable: !w.fullscreen, resizable: !w.fullscreen, fullScreenSettable: true,
    application: { name: w.app, path: (app && app.path) || "", bundleId: (app && app.bundleId) || undefined },
    bounds: w.fullscreen ? "fullscreen" : { position: { x: w.frame.x - (screen ? screen.frame.x : 0), y: w.frame.y - (screen ? screen.frame.y : 0) }, size: { width: w.frame.w, height: w.frame.h } },
  };
}
const around = (): Promise<any[]> => Promise.all([call("Windows", "Screens"), call("Apps", "Running"), call("Windows", "Focused")]);

export const WindowManagement = {
  DesktopType,
  async getActiveWindow(): Promise<any> {
    const [screens, apps, active] = await around();
    if (!active) throw new Error("No window is active");
    return toWindow(active, screens, apps, active);
  },
  async getWindowsOnActiveDesktop(): Promise<any[]> {
    const [screens, apps, active] = await around();
    const all = (await call("Windows", "List", true)).filter((w: any) => !w.minimized).map((w: any) => toWindow(w, screens, apps, active));
    const here = all.find((w: any) => w.active);
    return here ? all.filter((w: any) => w.desktopId === here.desktopId) : all;
  },
  async getDesktops(): Promise<any[]> {
    const [screens, , active] = await around();
    const on = active ? screenOf(active.frame, screens) : screens[0];
    return screens.map((s: any) => ({ id: String(s.id), screenId: String(s.id), size: { width: s.frame.w, height: s.frame.h }, active: s === on, type: DesktopType.User }));
  },
  async setWindowBounds(options: any): Promise<void> {
    const ref = refOf(options.id), { bounds } = options;
    if (bounds === "fullscreen") return call("Windows", "SetFullscreen", ref, true);
    const [all, screens] = await Promise.all([call("Windows", "List", true), call("Windows", "Screens")]);
    const now = all.find((w: any) => idOf(w) === options.id) || all.find((w: any) => w.pid === ref.pid && (ref.id === undefined ? w.index === ref.index : w.id === ref.id));
    if (!now) throw new Error("That window is gone");
    if (now.fullscreen) await call("Windows", "SetFullscreen", ref, false);
    const from = screenOf(now.frame, screens), to = options.desktopId === undefined ? from : screens.find((s: any) => String(s.id) === options.desktopId);
    if (!to) throw new Error("That desktop is gone");
    const position = bounds.position || {}, size = bounds.size || {}, or = (v: any, other: number) => (v === undefined ? other : v);
    await call("Windows", "Move", ref, {
      x: to.frame.x + or(position.x, now.frame.x - from.frame.x), y: to.frame.y + or(position.y, now.frame.y - from.frame.y), w: or(size.width, now.frame.w), h: or(size.height, now.frame.h),
    });
  },
};

// Raycast's tabs have numbers. Blood Type's ids are kept by the number handed out for each.
const tabIds: string[] = [];
function tabNumber(id: string): number {
  const at = tabIds.indexOf(id);
  return at < 0 ? tabIds.push(id) : at + 1;
}

/** Through Blood Type's own browser extension (docs/browser.md): the user is asked for each site. */
export const BrowserExtension = {
  async getTabs(): Promise<any[]> {
    return (await call("Browser", "Tabs")).map((t: any) => ({ id: tabNumber(t.id), url: t.url, title: t.title, favicon: t.icon, active: t.active }));
  },
  async getContent(options: any = {}): Promise<string> {
    const { tabId, cssSelector, format } = options || {};
    const tab = tabId === undefined ? undefined : tabIds[tabId - 1];
    if (tabId !== undefined && !tab) throw new Error("That tab isn't in the last list: call getTabs first");
    const page = await call("Browser", "Content", { ...(tab && { tab }), ...(cssSelector && { selector: cssSelector }), ...(format && { format }) });
    return page.text;
  },
};

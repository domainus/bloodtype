// bun test tools/plugin-tests
import { expect, test } from "bun:test";
import { load } from "./fake";

const win = (id: number | undefined, more = {}) => ({ pid: 7, index: id ?? 3, id, app: "Notes", title: "To Do", minimized: false, fullscreen: false, ...more });

function windows(list: () => Promise<object[]>) {
    const did: unknown[] = [];
    const say = (name: string) => async (...args: any[]) => void did.push([name, args[0].id ?? args[0], ...args.slice(1)]);
    const { added } = load("navigation", {
        Windows: { List: list, Focus: say("focus"), Minimize: say("minimize"), Close: say("close"), SetFullscreen: say("fullscreen") },
        Apps: { Running: async () => [{ pid: 7, name: "Notes", bundleId: "com.apple.Notes" }], Quit: say("quit"), Hide: say("hide") },
    });
    return { did, view: added["switch-windows"] };
}

test("lists windows and does what is picked to the right one", async () => {
    const { did, view } = windows(async () => [win(10), win(11, { title: "", minimized: true, fullscreen: true }), win(undefined)]);
    const { items } = await view.render();
    expect(items.map((i: any) => [i.id, i.title, i.icon.app])).toEqual([
        ["7:10", "To Do", "com.apple.Notes"], ["7:11", "Notes", "com.apple.Notes"], ["7:#3", "To Do", "com.apple.Notes"],
    ]);
    expect(await view.onAction("focus", "7:10")).toMatchObject({ close: true });
    await view.onAction("fullscreen", "7:11");
    expect(await view.onAction("close", "7:11")).toEqual({ reload: true });
    await view.onAction("quit", "7:11");
    expect(did).toEqual([["focus", 10], ["fullscreen", 11, false], ["close", 11], ["quit", 7]]);
});

test("says why the windows can't be listed", async () => {
    const { view } = windows(async () => { throw "Other apps' windows on Wayland need KDE Plasma"; });
    expect((await view.render()).emptyView.description).toBe("Other apps' windows on Wayland need KDE Plasma");
});

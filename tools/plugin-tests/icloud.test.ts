// Connect iCloud against a stand-in of Apple's server.
import { expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { calls, load } from "./harness";

const TYPED = { user: " ada@example.com ", password: "abcd-efgh-ijkl-mnop", calendars: true, contacts: true };

function screen(status = 207, calendars: any = [{ id: "u", source: "iCloud" }, { id: "f", source: "Calendar files" }]) {
    const sent: any[] = [], secrets: Record<string, string> = {};
    const home = mkdtempSync(join(tmpdir(), "icloud-"));
    const h = load("icloud", {
        platform: "linux", home,
        services: {
            Calendar: { Calendars: async () => (calendars instanceof Error ? Promise.reject(calendars) : calendars) },
            Contacts: { List: async () => [{}, {}] },
            Http: { Fetch: async (url: string, init: any) => (sent.push([url, init]), { status, headers: {}, body: "" }) },
            Secrets: { Set: async (k: string, v: string) => void (secrets[k] = v), Delete: async (k: string) => void delete secrets[k] },
        },
    });
    return { h, sent, secrets, view: h.views.connect, cache: `${home}/data/plugins/icloud/support/calendars` };
}

test("there is nothing of it on macOS", () => {
    expect(load("icloud", { platform: "macos" }).views).toEqual({});
});

test("a password iCloud takes is kept in the keyring and nowhere else", async () => {
    const { h, sent, secrets, view } = screen();
    expect((await view.render()).items.map((i: any) => i.id)).toEqual(["make", "enter"]);
    await view.onSubmit(TYPED);
    expect(sent.map(([url]) => url)).toEqual(["https://caldav.icloud.com/"]);
    expect(sent[0][1].headers.Authorization).toBe(`Basic ${Buffer.from("ada@example.com:abcd-efgh-ijkl-mnop").toString("base64")}`);
    expect(secrets).toEqual({ password: TYPED.password });
    expect(h.store.account).toMatchObject({ user: "ada@example.com", calendars: true, contacts: true });
    expect(JSON.stringify([h.store, h.log])).not.toContain("abcd-efgh");
    expect((await view.render()).items.map((i: any) => i.accessories[0].text)).toEqual(["1 calendar", "2 contacts"]);
});

test("Base64 of any length and letters", async () => {
    for (const user of ["a@b", "ä@bc", "日本@bcd"]) {
        const { sent, view } = screen();
        await view.onSubmit({ ...TYPED, user });
        expect(sent[0][1].headers.Authorization).toBe(`Basic ${Buffer.from(`${user}:${TYPED.password}`).toString("base64")}`);
    }
});

test("what is wrong shows at its field, and nothing is sent or kept", async () => {
    const { h, sent, view } = screen();
    await view.onAction("enter", "enter");
    await view.onSubmit({ user: "ada", password: "my own password", calendars: false, contacts: false });
    const errors = (await view.render()).fields.filter((f: any) => f.error).map((f: any) => f.id);
    expect([errors, sent, h.store]).toEqual([["user", "password", "contacts"], [], { form: true }]);
    const refused = screen(401);
    await refused.view.onAction("enter", "enter");
    await refused.view.onSubmit(TYPED);
    expect((await refused.view.render()).fields.find((f: any) => f.id === "password").error).toContain("Apple refused");
    expect([refused.h.store, refused.secrets]).toEqual([{ form: true }, {}]);
});

test("one half is turned off, and disconnecting leaves nothing", async () => {
    const { h, secrets, view, cache } = screen();
    await view.onSubmit(TYPED);
    await view.onAction("toggle", "contacts");
    expect(h.store.account).toMatchObject({ calendars: true, contacts: false });
    mkdirSync(cache, { recursive: true });
    writeFileSync(`${cache}/index.json`, "{}");
    await view.onAction("forget", "calendars");
    expect([h.store, secrets, existsSync(cache), calls(h, "Alert.Confirm").length]).toEqual([{}, {}, false, 1]);
    expect((await view.render()).items[0].id).toBe("make");
});

test("the password is taken however it was pasted", async () => {
    for (const password of ["abcdefghijklmnop", " ABCD-EFGH-IJKL-MNOP\n", "abcd efgh ijkl mnop", "abcd–efgh–ijkl–mnop"]) {
        const { secrets, view } = screen();
        await view.onSubmit({ ...TYPED, password });
        expect(secrets.password).toBe(TYPED.password);
    }
});

test("after Apple's page the command opens at the form, and keeps what was typed but the password", async () => {
    const { h, view } = screen(401);
    expect(await view.onAction("make", "make")).toEqual({ close: true });
    expect(calls(h, "Open.Url")[0][0]).toStartWith("https://account.apple.com/");
    await view.onSubmit({ ...TYPED, contacts: false });
    const fields = Object.fromEntries((await view.render()).fields.map((f: any) => [f.id, f.value]));
    expect(fields).toEqual({ user: "ada@example.com", password: undefined, calendars: true, contacts: false });
    await view.onAction("intro", null);
    expect((await view.render()).kind).toBe("list");
});

test("a half that can't be read says why, and can be tried again", async () => {
    const { h, view } = screen(207, [{ id: "icloud", source: "iCloud can't be reached" }]);
    await view.onSubmit(TYPED);
    const [calendars, contacts] = (await view.render()).items;
    expect([calendars.subtitle, calendars.actions[0].id, contacts.actions[0].id]).toEqual(["iCloud can't be reached", "again", "open"]);
    const before = h.store.account.since;
    await view.onAction("again", "calendars");
    expect(h.store.account.since).toBeGreaterThanOrEqual(before);
    await view.onAction("open", "contacts");
    expect(calls(h, "BloodType.Run")).toEqual([["run", { action: "plugin:contacts.search" }]]);
});

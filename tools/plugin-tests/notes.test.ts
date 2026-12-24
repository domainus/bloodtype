import { expect, test } from "bun:test";
import { calls, load } from "./harness";

const NOTES = [
    { action: "file:/n/Plan.md", title: "Plan", kind: "Note", detail: "Plan", path: "/n/Plan.md", changed_ms: 5, text: "# Plan", pinned: true },
    { action: "file:/n/Diary.md", title: "Diary", kind: "Note", detail: "Diary", path: "/n/Diary.md", changed_ms: 9, text: "Diary" },
];

const start = (notes = NOTES) => {
    const ran: any[] = [];
    const h = load("notes", { services: { BloodType: { Run: async (name: string, with_?: any) => {
        ran.push([name, with_]);
        if (name === "notes.list") return { reply: "items", items: notes, micros: 0 };
        if (name === "notes.show") return { reply: "answer", text: `as ${with_.form}` };
        return { reply: "done", message: "" };
    } } } });
    return { h, ran };
};

test("pinned notes have their own section, and none is drawn without one", async () => {
    const { h } = start();
    const view = await h.views.search.render({}, "");
    expect(view.sections.map((s: any) => [s.title, s.items.map((i: any) => i.id)])).toEqual([["Pinned", ["Plan"]], ["Notes", ["Diary"]]]);
    const plain = await start([NOTES[1]]).h.views.search.render({}, "");
    expect(plain.sections.map((s: any) => s.title)).toEqual([""]);
    expect((await start([]).h.views.search.render({}, "")).sections).toEqual([]);
});

test("a row pins, unpins and copies its note in the form asked for", async () => {
    const { h, ran } = start();
    expect(await h.views.search.onAction("unpin", "Plan")).toEqual({ reload: true });
    await h.views.search.onAction("pin", "Diary");
    await h.views.search.onAction("copy html", "Plan");
    await h.views.search.onAction("copy", "Plan");
    expect(ran).toEqual([
        ["notes.pin", { name: "Plan", on: false }], ["notes.pin", { name: "Diary", on: true }],
        ["notes.show", { name: "Plan", form: "html" }], ["notes.show", { name: "Plan", form: "markdown" }],
    ]);
    expect(calls(h, "Clipboard.WriteText")).toEqual([["as html"], ["as markdown"]]);
});

test("Create Daily Note asks for today's and closes the launcher", async () => {
    const { h, ran } = start();
    expect(await h.commands.daily.run()).toEqual({ close: true });
    expect(ran).toEqual([["notes.daily", undefined]]);
});

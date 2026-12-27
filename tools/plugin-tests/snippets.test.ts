import { expect, test } from "bun:test";
import { mkdtempSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { calls, load } from "./harness";
import x from "../../plugins/snippets/exchange.js";

const g = (name: string, text: string, keyword = "", tags: string[] = []) => ({ name, text, keyword, tags });

test("Raycast's JSON goes in and out", () => {
    const all = [g("Email", "a@b.c", "@@", ["Work"]), g("Home", 'line "one"\ntwo')];
    expect(x.fromJson(x.toJson(all))).toEqual({ found: all, left: 0 });
    expect(x.fromJson('[{"name":"A","text":"t","keyword":"two words"},{"name":"no text"},3]')).toEqual({ found: [g("A", "t")], left: 2 });
    expect(() => x.fromJson("{}")).toThrow("isn't a list");
    expect(() => x.fromJson("[")).toThrow("valid JSON");
});

test("Espanso's matches", () => {
    const yaml = `# mine
global_vars: []
matches:
  # Simple
  - trigger: ":hi"   # a comment
    replace: "Hi \\"you\\"\\nthere"
  - trigger: ':it'
    label: It's
    replace: 'it''s $|$ here'
  - triggers: [":a", ":b"]
    replace: plain # not this
  - trigger: ":sig"
    replace: |
      Regards,
        Me

      # not a comment
    word: true
  - trigger: ":fold"
    replace: >-
      one
      two
  - trigger: ":now"
    replace: "{{mydate}}"
    vars:
      - name: mydate
        type: date
  - regex: "x+"
    replace: "y"

other: 1
`;
    expect(x.fromEspanso(yaml)).toEqual({
        found: [g(":hi", 'Hi "you"\nthere', ":hi"), g("It's", "it's {cursor} here", ":it"), g(":a", "plain", ":a"), g(":b", "plain", ":b"), g(":sig", "Regards,\n  Me\n\n# not a comment", ":sig"), g(":fold", "one two", ":fold")],
        left: 2,
    });
    expect(x.fromEspanso('matches:\n- trigger: "a"\n  replace: "b"\n').found).toEqual([g("a", "b", "a")]);
    expect(() => x.fromEspanso("a: 1")).toThrow("no Espanso");
});

test("a text file is one snippet", () => {
    expect(x.fromFile("/x/Sign off.txt", "Bye\r\nMe\n\n").found).toEqual([g("Sign off", "Bye\nMe")]);
    expect(x.fromFile("/x/empty.md", "\n")).toEqual({ found: [], left: 1 });
});

test("duplicates are skipped and taken keywords set aside", () => {
    const here = [g("A", "a", ";a"), g("Lost", "l")];
    const p = x.plan(here, [g("A", "a", ";a"), g("B", "b", ";a"), g("C", "c", ";c"), g("D", "d", ";c"), g("C", "c", ";c"), g("Lost", "l", ";a")]);
    expect(p.add.map((s: any) => s.name)).toEqual(["C"]);
    expect(p.taken.map((s: any) => s.name)).toEqual(["B", "D"]);
    expect(p.same).toBe(3);
    expect(x.tags(" Work, home ,work,, ")).toEqual(["Work", "home"]);
});

test("the forms export a file and import it again", async () => {
    const dir = mkdtempSync(`${tmpdir()}/it's a "test" $HOME `);
    const h = load("snippets", { store: { snippets: [{ id: "1", name: "A", keyword: ";a", text: "été $(x)\n'q'", tags: ["T"], at: 1 }] } });
    expect(await h.views.export.onSubmit({ folder: [dir] }, {})).toEqual({ pop: true });
    await h.views.export.onSubmit({ folder: [dir] }, {});
    const files = readdirSync(dir).sort();
    expect(files.length).toBe(2);
    writeFileSync(`${dir}/note.txt`, "Some text\n");
    writeFileSync(`${dir}/other.json`, '[{"name":"B","text":"b","keyword":";a"}]');

    const again = load("snippets", { store: {}, confirm: false });
    expect(await again.views.import.onSubmit({ files: [], folder: [dir] }, {})).toEqual({ pop: true });
    expect(again.store.snippets.map((s: any) => [s.name, s.keyword, s.text, s.tags])).toEqual([["A", ";a", "été $(x)\n'q'", ["T"]], ["note", "", "Some text", []]]);
    expect(calls(again, "Alert.Confirm").length).toBe(1);
    expect(calls(again, "Toast.Show")[0][0]).toMatchObject({ title: "Imported 2 snippets", message: "1 duplicate skipped, 1 not imported" });

    again.confirm = true;
    await again.views.import.onSubmit({ files: [`${dir}/other.json`], folder: [] }, {});
    expect(again.store.snippets.at(-1)).toMatchObject({ name: "B", keyword: "" });
    expect(await again.views.import.onSubmit({ files: [`${dir}/none.json`], folder: [] }, {})).toEqual({ reload: true });
    expect(again.views.import.render().fields[0].error).toBe("Can't read none.json");
});

test("macOS's Text Replacements, without those turned off", () => {
    const plist = JSON.stringify([{ on: 1, replace: "omw", with: "On my way!" }, { on: 0, replace: "off", with: "x" }, { on: 1, replace: "two words", with: "y" }, { replace: "empty", with: " " }]);
    expect(x.fromReplacements(plist)).toEqual({ found: [g("omw", "On my way!", "omw"), g("two words", "y")], left: 2 });
    expect(load("snippets", { platform: "linux" }).commands["import-replacements"]).toBeUndefined();
});

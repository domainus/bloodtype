// The fixture extension end to end. libs/plugins/raycast_generated_tests.blood does the same with
// the committed build in Psychoscript, so this holds only what is easier to see here.
import { expect, test } from "bun:test";
import { build } from "../src/build";
import { FIXTURE, start } from "./harness";

const open = async (world = {}) => start(await build(FIXTURE), world);

test("the list renders everything it was given", async () => {
  const list = await (await open()).render("hello");
  expect(list).toMatchObject({ kind: "list", placeholder: "Search planets (1)", dropdown: { tooltip: "Kind", storeValue: true, items: [{ value: "all" }], sections: [{ title: "Kinds" }] } });
  const earth = list.sections[0].items.find((i: any) => i.id === "earth");
  expect(earth).toMatchObject({ title: "Earth", icon: { symbol: "globe", tint: "orange" }, detail: "**Earth** has 1 moons.", accessories: [{ text: "1", icon: { symbol: "moon" }, tooltip: "Moons" }] });
  expect(earth.actions.map((a: any) => a.id ?? a.section)).toEqual(["show-details", "star", "Share"]);
});

test("the gallery and the note form render, with nothing logged", async () => {
  const p = await open();
  const gallery = await p.render("gallery");
  expect(gallery).toMatchObject({ kind: "grid" });
  expect(gallery.items.map((i: any) => i.title)).toEqual(["No such colour", "Circle"]);
  expect((await p.render("new-note")).fields.map((f: any) => f.type)).toEqual(["description", "text", "date", "separator", "dropdown", "tags", "checkbox"]);
  expect(p.logs).toEqual([]);
});

test("the greeting counts across launches", async () => {
  const p = await open({ store: { "local:greetings": 4 } });
  expect(await p.command("hello-raycast.greet", { arguments: { name: "Ann" } })).toBeNull();
  expect(p.called("Toast.Show")[0][0]).toMatchObject({ title: "Hello Ann!", message: "Greeting 5" });
  expect(p.called("HUD.Show")).toEqual([["Hello Ann!: Greeting 5"]]);
  expect(p.store).toEqual({ "local:greetings": 5 });
});

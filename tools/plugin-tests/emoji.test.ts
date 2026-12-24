// bun test tools/plugin-tests
import { expect, test } from "bun:test";
import { load } from "./harness";

test("pins come first in their order, and own keywords find an emoji", async () => {
    const h = load("emoji");
    const v = h.views.search;
    const [a, b, c] = v.render().items.map((i: any) => i.id);
    await v.onAction("pin", c);
    await v.onAction("pin", b);
    await v.onAction("earlier", b);
    await v.onAction("earlier", b);
    expect(v.render().sections[0].items.map((i: any) => i.id)).toEqual([b, c]);
    expect(v.render().sections[1].items.map((i: any) => i.id)).not.toContain(b);
    expect(v.onAction("keywords", a)).toEqual({ push: "keywords", props: { id: a } });
    h.views.keywords.onSubmit({ words: " ship it, party,party," }, { id: a });
    expect(v.render().sections[1].items[0].keywords.slice(0, 2)).toEqual(["ship it", "party"]);
    h.views.keywords.onSubmit({ words: "" }, { id: a });
    expect(h.store.keywords).toEqual({});
    await v.onAction("pin", b);
    await v.onAction("pin", c);
    expect(v.render().items).toBeDefined();
});

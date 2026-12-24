// Components, hooks, actions and navigation, under Blood Type's own runtime.js.
import { expect, test } from "bun:test";
import { sample } from "./harness";

const API = `import { Action, ActionPanel, Detail, Form, Grid, Icon, List, useNavigation, showToast, popToRoot, closeMainWindow } from "@raycast/api";
import React, { createContext, Fragment, memo, useCallback, useContext, useEffect, useMemo, useReducer, useRef, useState } from "react";\n`;

test("React's hooks keep state between hooks of a view", async () => {
  const p = await sample(API + `
    const Name = createContext("nobody");
    const Row = memo(({ n }: { n: number }) => { const name = useContext(Name); const [own, setOwn] = useState(0);
      return <List.Item key={n} id={"row-" + n} title={name + " " + n + " " + own} actions={<ActionPanel><Action title="Own" onAction={() => setOwn((o) => o + 1)} /></ActionPanel>} />; });
    export default function Main() {
      const [count, add] = useReducer((s: number, by: number) => s + by, 1);
      const [doubled, setDoubled] = useState(0);
      const renders = useRef(0); renders.current++;
      const bump = useCallback(() => add(1), []);
      const title = useMemo(() => "Count " + count, [count]);
      useEffect(() => { setDoubled(count * 2); return () => console.log("left " + count); }, [count]);
      return <Name.Provider value="Ann"><List navigationTitle={title + " " + doubled}>
        <Fragment>{Array.from({ length: count }, (_, n) => <Row key={n} n={n} />)}</Fragment>{false}{null}
        <List.Item title="Bump" actions={<ActionPanel><Action title="Bump" onAction={bump} /></ActionPanel>} /></List></Name.Provider>;
    }`);
  const first = await p.render("main");
  expect(first.title).toBe("Count 1 2");
  expect(first.items.map((i: any) => i.title)).toEqual(["Ann 0 0", "Bump"]);
  expect(await p.hook("main", "onAction", "own", "row-0", null)).toEqual({ reload: true });
  expect((await p.render("main")).items[0].title).toBe("Ann 0 1");
  const bump = first.items[1].id;
  expect(await p.hook("main", "onAction", "bump", bump, null)).toEqual({ reload: true });
  const second = await p.render("main");
  expect(second.title).toBe("Count 2 4");
  expect(second.items.map((i: any) => i.title)).toEqual(["Ann 0 1", "Ann 1 0", "Bump"]);
  expect(p.logs).toContain("left 1");
  // Opened anew, it starts again.
  expect((await p.render("main")).title).toBe("Count 1 2");
});

test("effects run after the children's, in order", async () => {
  const p = await sample(API + `
    const Said = ({ name, children }: any) => { useEffect(() => { console.log(name); return () => console.log("left " + name); }, [name]); return children || <List.Item title={name} />; };
    export default () => { useEffect(() => console.log("main"), []); return <List><Said name="outer"><Said name="a" /><Said name="b" /></Said></List>; };`);
  await p.render("main");
  expect(p.logs).toEqual(["a", "b", "outer", "main"]);
});

test("actions become built-in kinds, and callbacks run here", async () => {
  const p = await sample(API + `
    export default () => <List><List.Item id="a" title="A" actions={<ActionPanel title="P">
      <Action title="Run" icon={Icon.Play} style={Action.Style.Destructive} shortcut={{ modifiers: ["cmd", "opt"], key: "arrowUp" }} onAction={async () => { await showToast({ title: "Ran" }); await closeMainWindow(); }} />
      <Action title="Run" onAction={() => { throw new Error("it broke"); }} />
      <Action.CopyToClipboard content={42} />
      <Action.CopyToClipboard title="Copy, Then" content="text" onCopy={() => console.log("copied")} />
      <Action.Paste content="p" /><Action.OpenInBrowser url="https://example.com" /><Action.Open title="Open" target="/tmp/x" application="TextEdit" />
      <Action.ShowInFinder path="/tmp/x" /><Action.ToggleQuickLook />
      <ActionPanel.Submenu title="More"><Action title="Deep" onAction={() => {}} /></ActionPanel.Submenu>
      <ActionPanel.Section title="S"><Action.PickDate title="When" onChange={(d) => console.log("on " + (d ? d.toISOString() : null))} /></ActionPanel.Section>
    </ActionPanel>} /></List>;`);
  const { actions } = (await p.render("main")).items[0];
  expect(actions.map((a: any) => a.kind ?? "section")).toEqual(["Plugin", "Plugin", "Copy", "Plugin", "Paste", "OpenInBrowser", "Open", "ShowInFinder", "ToggleQuickLook", "Submenu", "section"]);
  expect(actions[0]).toMatchObject({ id: "run", title: "Run", icon: { symbol: "play" }, shortcut: "cmd+alt+up", style: "destructive" });
  expect(actions[1].id).toBe("run-2");
  expect(actions[2].content).toBe("42");
  expect(actions[6]).toMatchObject({ target: "/tmp/x", app: "TextEdit" });
  expect(await p.hook("main", "onAction", "run", "a", null)).toMatchObject({ close: true });
  expect(p.called("Toast.Show")[0][0]).toMatchObject({ title: "Ran" });
  await expect(p.hook("main", "onAction", "run-2", "a", null)).rejects.toThrow("it broke");
  await p.hook("main", "onAction", actions[3].id, "a", null);
  expect(p.called("Clipboard.WriteText")).toEqual([["text"]]);
  await p.hook("main", "onAction", "when", "a", null, "2026-12-24T00:00:00.000Z");
  expect(p.logs).toEqual(["copied", "on 2026-12-24T00:00:00.000Z"]);
});

test("push opens a screen with its own state, and going back keeps the first one's", async () => {
  const p = await sample(API + `
    function Second({ from }: { from: string }) { const { pop } = useNavigation(); const [n, setN] = useState(0);
      return <Detail markdown={from + n} actions={<ActionPanel><Action title="More" onAction={() => setN(n + 1)} /><Action title="Done" onAction={pop} /></ActionPanel>} />; }
    export default function Main() { const { push } = useNavigation(); const [seen, setSeen] = useState(0);
      return <Detail markdown={"seen " + seen} actions={<ActionPanel><Action title="Go" onAction={() => push(<Second from="main " />, () => setSeen((s) => s + 1))} />
        <Action.Push title="Push" target={<Second from="action " />} /></ActionPanel>} />; }`);
  expect((await p.render("main")).markdown).toBe("seen 0");
  const nav = await p.hook("main", "onAction", "go", null, null);
  expect(nav.push).toBe("raycast-pushed");
  expect((await p.render("raycast-pushed", nav.props)).markdown).toBe("main 0");
  expect(await p.hook("raycast-pushed", "onAction", "more", null, nav.props)).toEqual({ reload: true });
  expect((await p.render("raycast-pushed", nav.props)).markdown).toBe("main 1");
  expect(await p.hook("raycast-pushed", "onAction", "done", null, nav.props)).toEqual({ pop: true });
  await p.render("main"); // Which is how Blood Type shows the screen below again.
  expect((await p.render("main", null, "", null)).markdown).toMatch(/^seen [01]$/);
  const other = await p.hook("main", "onAction", "push", null, null);
  expect(other.props).not.toEqual(nav.props);
  expect((await p.render("raycast-pushed", other.props)).markdown).toBe("action 0");
  expect((await p.render("raycast-pushed", { __raycastPushId: "push:gone" })).markdown).toContain("no longer open");
});

test("a list filters for itself, or by the extension's own search handler", async () => {
  const p = await sample(API + `
    export default function Main() { const [text, setText] = useState("");
      return <List onSearchTextChange={setText} throttle><List.Item id="echo" title={"You typed " + text} /></List>; }`);
  expect(await p.render("main")).toMatchObject({ searchable: true, throttle: true });
  expect((await p.hook("main", "onSearch", "abc", null, null)).items[0].title).toBe("You typed abc");
  const plain = await sample(API + `export default () => <List><List.Item id="x" title="X" keywords={["y"]} /></List>;`);
  const data = await plain.render("main");
  expect(data.searchable).toBeUndefined();
  expect(data.items[0].keywords).toEqual(["y"]);
});

test("grids, accessories, metadata and an empty view", async () => {
  const p = await sample(API + `
    export default () => <Grid columns={4} aspectRatio="16/9" fit={Grid.Fit.Fill} inset={Grid.Inset.Small} searchBarAccessory={<Grid.Dropdown tooltip="T" defaultValue="b"><Grid.Dropdown.Item title="A" value="a" /><Grid.Dropdown.Item title="B" value="b" /></Grid.Dropdown>}>
      <Grid.EmptyView title="None" actions={<ActionPanel><ActionPanel.Section><Action title="Add" onAction={() => {}} /></ActionPanel.Section></ActionPanel>} />
      <Grid.Section title="S"><Grid.Item id="g" title="G" content={{ value: { color: "#112233" }, tooltip: "Dark" }} /></Grid.Section></Grid>;`);
  const grid = await p.render("main");
  expect(grid).toMatchObject({ kind: "grid", columns: 4, aspectRatio: "16/9", fit: "fill", inset: "small", dropdown: { value: "b" }, emptyView: { title: "None", actions: [{ id: "add" }] } });
  expect(grid.sections[0].items[0]).toMatchObject({ id: "g", icon: { color: "#112233" }, tooltip: "Dark" });
  const list = await sample(API + `
    export default () => <List isShowingDetail><List.Item title="One" accessories={[{ date: new Date(5000), text: "t", icon: Icon.Star, tooltip: "tip" }, {}]}
      detail={<List.Item.Detail metadata={<List.Item.Detail.Metadata><List.Item.Detail.Metadata.Label title="L" text={{ value: "v", color: "#ff0000" }} /></List.Item.Detail.Metadata>} />} /><List.Item title="Two" /><List.Item title="Two" /></List>;`);
  const rows = (await list.render("main")).items;
  expect(rows[0].accessories).toEqual([{ text: "t", icon: { symbol: "star" }, tooltip: "tip" }, { date: 5000, tooltip: "tip" }]);
  expect(rows[0].metadata).toEqual([{ type: "label", title: "L", text: "v", color: "#ff0000" }]);
  expect(new Set(rows.map((r: any) => r.id)).size).toBe(3);
});

test("a form converts its values, validates, resets and runs onChange", async () => {
  const p = await sample(API + `import { useForm } from "@raycast/utils";
    export default function Main() {
      const { handleSubmit, itemProps, reset } = useForm({ initialValues: { name: "", size: "s" }, validation: { name: (v: any) => (v && v.length > 2 ? undefined : "Too short") },
        onSubmit: (v: any) => { console.log(JSON.stringify(v)); reset(); } });
      return <Form actions={<ActionPanel><Action.SubmitForm title="Go" onSubmit={handleSubmit} /><Action title="Mine" onAction={() => {}} /><Action.CopyToClipboard content="c" /></ActionPanel>}>
        <Form.TextField title="Name" {...itemProps.name} />
        <Form.Dropdown title="Size" {...itemProps.size}><Form.Dropdown.Item title="Same" value="s" /><Form.Dropdown.Item title="Same" value="m" /></Form.Dropdown>
        <Form.FilePicker id="files" allowMultipleSelection={false} />{itemProps.name.value === "Robert" && <Form.Description text="Hi Bob" />}</Form>; }`);
  const form = await p.render("main");
  expect(form.actions.map((a: any) => a.kind)).toEqual(["Plugin", "Copy"]);
  expect(p.logs.join()).toContain('The action "Mine" isn\'t shown');
  expect(form.fields).toMatchObject([{ id: "name", type: "text", value: "" }, { id: "size", options: ["Same", "Same (m)"], value: "Same" }, { id: "files", type: "file", multiple: false }]);
  const typed = (name: string, size = "Same") => ({ name, size, files: [] });
  expect(await p.hook("main", "onSubmit", typed("Al"), null)).toEqual({ reload: true });
  expect((await p.render("main")).fields[0].error).toBe("Too short");
  // Typing clears the error, and what is typed alone asks for no reload.
  expect(await p.hook("main", "onChange", "name", typed("Alan"), null)).toEqual({ reload: true });
  expect((await p.render("main")).fields[0].error).toBeUndefined();
  expect(await p.hook("main", "onChange", "name", typed("Alana"), null)).toBeNull();
  expect(await p.hook("main", "onChange", "name", typed("Robert"), null)).toEqual({ reload: true });
  expect((await p.render("main")).fields.at(-1)).toMatchObject({ type: "description", text: "Hi Bob" });
  expect(await p.hook("main", "onChange", "size", typed("Robert", "Same (m)"), null)).toBeNull();
  expect(await p.hook("main", "onSubmit", typed("Robert", "Same (m)"), null)).toEqual({ reload: true });
  expect(p.logs.at(-1)).toBe('{"name":"Robert","size":"m","files":[]}');
  // Reset: a new id is what makes Blood Type drop the typed text, and values still come back by the old one.
  const [name] = (await p.render("main")).fields;
  expect(name).toMatchObject({ value: "" });
  expect(name.id).not.toBe("name");
  await p.hook("main", "onSubmit", { [name.id]: "Second", size: "Same", files: [] }, null);
  expect(p.logs.at(-1)).toContain('"name":"Second"');
});

test("a field with a defaultValue keeps what the user typed", async () => {
  const p = await sample(API + `export default () => { const [k, setK] = useState("a"); return <Form><Form.TextField id="free" defaultValue="start" />
    <Form.TextField id="k" value={k} onChange={setK} />{k === "b" && <Form.Description text="b" />}</Form>; }`);
  expect((await p.render("main")).fields[0]).toMatchObject({ id: "free", value: "start" });
  expect(await p.hook("main", "onChange", "k", { free: "mine", k: "b" }, null)).toEqual({ reload: true });
  // The same id and value as before: that is what leaves the user's text alone.
  expect((await p.render("main")).fields).toMatchObject([{ id: "free", value: "start" }, { id: "k", value: "b" }, { text: "b" }]);
  expect(await p.hook("main", "onChange", "k", { free: "mine", k: "bc" }, null)).toEqual({ reload: true });
  await p.render("main");
  expect(await p.hook("main", "onChange", "k", { free: "mine", k: "bcd" }, null)).toBeNull();
});

test("a component that never settles fails with a reason", async () => {
  const p = await sample(API + `export default function Main() { const [n, setN] = useState(0); setN(n + 1); return <Detail markdown={String(n)} />; }`);
  await expect(p.render("main")).rejects.toThrow("Too many re-renders");
  const broken = await sample(API + `export default function Main(): any { throw new Error("no data"); }`);
  await expect(broken.render("main")).rejects.toThrow("no data");
});

test("class components keep state, run their lifecycle and take refs and context", async () => {
  const p = await sample(API + `
    import { Component, PureComponent, createRef } from "react";
    const Name = createContext("nobody");
    const counter = createRef<any>();
    class Counter extends Component<any, any> {
      static contextType = Name;
      static defaultProps = { unit: "x" };
      state = { count: this.props.from };
      static getDerivedStateFromProps(props: any, state: any) { return { doubled: state.count * 2 }; }
      componentDidMount() { console.log("mounted"); this.setState({ count: this.state.count + 1 }, () => console.log("then " + this.state.count)); }
      componentDidUpdate(props: any, state: any) { if (state.count !== this.state.count) console.log(state.count + " to " + this.state.count); }
      componentWillUnmount() { console.log("gone"); }
      add() { this.setState((s: any) => ({ count: s.count + 1 })); this.setState((s: any) => ({ count: s.count + 1 })); }
      render() { return <List.Item id="c" title={this.context + " " + this.state.count + this.props.unit + " " + this.state.doubled} />; }
    }
    class Plain extends PureComponent<any> { render() { return this.props.children; } }
    export default () => {
      const [shown, show] = useState(true);
      return <Name.Provider value="Ann"><List><Plain>{shown ? <Counter ref={counter} from={1} /> : null}</Plain>
        <List.Item id="a" title="A" actions={<ActionPanel><Action title="Add" onAction={() => counter.current.add()} /><Action title="Hide" onAction={() => show(false)} /></ActionPanel>} /></List></Name.Provider>;
    };`);
  expect((await p.render("main")).items[0].title).toBe("Ann 2x 4");
  expect(p.logs).toEqual(["mounted", "1 to 2", "then 2"]);
  await p.hook("main", "onAction", "add", "a", null);
  expect((await p.render("main")).items[0].title).toBe("Ann 4x 8");
  await p.hook("main", "onAction", "hide", "a", null);
  expect((await p.render("main")).items.length).toBe(1);
  expect(p.logs.slice(3)).toEqual(["2 to 4", "gone"]);
});

test("an error boundary shows its fallback, and an error without one still fails", async () => {
  const p = await sample(API + `
    import { Component } from "react";
    class Boundary extends Component<any, any> {
      state = { error: null as any };
      static getDerivedStateFromError(error: any) { return { error }; }
      componentDidCatch(error: any) { console.log("caught " + error.message); }
      componentDidMount() { console.log("mounted"); }
      render() { return this.state.error ? <List.Item title={"Failed: " + this.state.error.message} /> : this.props.children; }
    }
    const Bad = () => { useEffect(() => console.log("never")); throw new Error("no luck"); };
    export default () => <List><Boundary><List.Item title="lost" /><Bad /></Boundary><List.Item title="kept" /></List>;`);
  expect((await p.render("main")).items.map((i: any) => i.title)).toEqual(["Failed: no luck", "kept"]);
  expect(p.logs).toEqual(["caught no luck", "mounted"]);
  const q = await sample(API + `const Bad = () => { throw new Error("no luck"); }; export default () => <List><Bad /></List>;`);
  await expect(q.render("main")).rejects.toThrow("no luck");
});

test("lazy and use wait for their promise, within Suspense or without", async () => {
  const source = (open: string, close: string) => API + `
    import { Suspense, lazy, use, cache } from "react";
    const load = cache((n: number) => new Promise<string>((done) => setTimeout(() => done("row " + n), 5)));
    const one = load(1);
    const Lazy = lazy(() => import("./part"));
    const Name = createContext("Ann");
    const Row = () => { const [n] = useState(() => { console.log("state"); return 7; }); useEffect(() => { console.log("effect"); }, []); return <List.Item title={use(one) + " " + n + use(Name)} />; };
    export default () => <List><List.Item title="first" />${open}<Row /><Lazy title="lazy" />${close}</List>;`;
  const files = { "src/part.tsx": `import { List } from "@raycast/api"; export default ({ title }: any) => <List.Item title={title} />;` };
  for (const [open, close] of [["<Suspense fallback={<List.Item title='wait' />}>", "</Suspense>"], ["", ""]]) {
    const p = await sample(source(open, close), {}, { files });
    expect((await p.render("main")).items.map((i: any) => i.title)).toEqual(["first", "row 1 7Ann", "lazy"]);
    expect(p.logs).toEqual(["state", "effect"]);
  }
  const failed = await sample(API + `import { use } from "react"; const bad = Promise.reject(new Error("offline")); export default () => <List>{use(bad)}</List>;`);
  await expect(failed.render("main")).rejects.toThrow("offline");
});

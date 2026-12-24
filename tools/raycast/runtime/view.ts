// A tree of Raycast components as the `ViewData` Blood Type draws, with the callbacks it leaves
// behind.
import type { Node } from "./react";
import type { Root } from "./root";
import { flatten, toActions, type Panel } from "./actions";
import { toColor, toImage, toMarkdown } from "./images";
import { toCard } from "./widget";
import { toFields, type Field } from "./form";

export interface View {
  data: any;
  /** The extension says it waits for something. */
  loading: boolean;
  handlers: Map<string, (date?: string) => any>;
  dropdown: { first: string | null; onChange: ((value: string) => void) | null } | null;
  onSearch: ((query: string) => void) | null;
  onSelect: ((id: string | null) => void) | null;
  onLoadMore: (() => void) | null;
  onSubmit: ((values: any) => any) | null;
  fields: Map<string, Field>;
}

const text = (v: any): string | undefined => (v === null || v === undefined || v === "" ? undefined : String(v));
/** `"title"` or `{ value, tooltip }`. */
const valued = (v: any): { value: any; tooltip?: string } => (v && typeof v === "object" && "value" in v ? v : { value: v });

export function toView(nodes: Node[], root: Root): View {
  const view: View = { data: null, loading: false, handlers: new Map(), dropdown: null, onSearch: null, onSelect: null, onLoadMore: null, onSubmit: null, fields: new Map() };
  const node = nodes.find((n) => n.kind === "List" || n.kind === "Grid" || n.kind === "Detail" || n.kind === "Form" || n.kind.startsWith("Widget."));
  if (!node) view.data = { kind: "detail", markdown: "" };
  else if (node.kind === "Detail") view.data = detail(node, root, view);
  else if (node.kind.startsWith("Widget.")) view.data = toCard(node, panel(root, view, null));
  else if (node.kind === "Form") view.data = form(node, root, view);
  else view.data = rows(node, root, view);
  view.loading = !!node && node.props.isLoading === true;
  return view;
}

function panel(root: Root, view: View, item: string | null): Panel {
  return { root, item, handlers: view.handlers, used: {}, form: null };
}

function detail(node: Node, root: Root, view: View): any {
  return {
    kind: "detail", title: text(node.props.navigationTitle), markdown: toMarkdown(node.props.markdown),
    metadata: metadata(node.props.metadata), actions: toActions(node.props.actions, panel(root, view, null)),
  };
}

function form(node: Node, root: Root, view: View): any {
  const at = Object.assign(panel(root, view, null), { form: { submit: node.props.onSubmit || null, found: false } });
  const actions = toActions(node.props.actions, at);
  view.onSubmit = at.form.submit;
  const link = node.props.searchBarAccessory;
  return {
    kind: "form", title: text(node.props.navigationTitle), drafts: node.props.enableDrafts === true ? true : undefined,
    link: link && link.kind === "Form.LinkAccessory" ? { title: String(link.props.text || link.props.target), url: String(link.props.target) } : undefined,
    fields: toFields(node.children, view.fields), actions,
  };
}

function rows(node: Node, root: Root, view: View): any {
  const p = node.props;
  const grid = node.kind === "Grid";
  view.onSearch = p.onSearchTextChange || null;
  view.onSelect = p.onSelectionChange || null;
  // With its own search handler an extension filters for itself, unless `filtering` says otherwise.
  const filtering = p.filtering === undefined ? !p.onSearchTextChange : !!p.filtering;
  const searchable = !!p.onSearchTextChange || !filtering;
  const wanted = filtering && searchable ? root.searched.trim().toLowerCase() : "";
  const used = new Set<string>();
  const read = (all: Node[]) => all.filter((n) => n.kind === node.kind + ".Item").map((n) => row(n, root, view, used, grid, p.isShowingDetail === true))
    .filter((r) => !wanted || [r.title, r.subtitle].concat(r.keywords || []).some((t) => t && t.toLowerCase().includes(wanted)));
  const sections = node.children.filter((n) => n.kind === node.kind + ".Section")
    .map((n) => ({ title: text(n.props.title), subtitle: text(n.props.subtitle), items: read(n.children) }));
  const empty = node.children.find((n) => n.kind === node.kind + ".EmptyView");
  // Raycast offers a list's own actions only while it has no rows.
  const spare = (empty && empty.props.actions) || p.actions;
  const data: any = {
    kind: grid ? "grid" : "list", title: text(p.navigationTitle), placeholder: text(p.searchBarPlaceholder), isLoading: p.isLoading === true ? true : undefined,
    items: read(node.children), sections: sections.length ? sections : undefined, selectedItemId: text(p.selectedItemId),
    searchable: searchable || undefined, throttle: (searchable && p.throttle === true) || undefined, searchText: typeof p.searchText === "string" ? p.searchText : undefined,
    emptyView: empty || spare ? {
      title: text(empty && empty.props.title), description: text(empty && empty.props.description), icon: toImage(empty && empty.props.icon),
      actions: flatten(toActions(spare, panel(root, view, null))),
    } : undefined,
  };
  if (grid) Object.assign(data, cells(p));
  if (p.pagination) {
    view.onLoadMore = p.pagination.onLoadMore || null;
    data.pagination = { hasMore: p.pagination.hasMore === true, pageSize: p.pagination.pageSize };
  }
  if (p.searchBarAccessory && p.searchBarAccessory.kind === "Dropdown") dropdown(p.searchBarAccessory, root, view, data);
  return data;
}

const RATIOS = ["1", "3/2", "2/3", "4/3", "3/4", "16/9", "9/16"];
const SIZES: Record<string, number> = { small: 8, medium: 5, large: 3 };

function cells(p: any): any {
  return {
    columns: p.columns || SIZES[p.itemSize] || 5,
    aspectRatio: RATIOS.includes(p.aspectRatio) ? p.aspectRatio : undefined,
    fit: p.fit === "fill" ? "fill" : undefined,
    inset: ["small", "medium", "large"].includes(p.inset) ? p.inset : "none",
  };
}

function dropdown(node: Node, root: Root, view: View, data: any): void {
  const p = node.props;
  const choice = (n: Node) => ({ title: String(n.props.title), value: String(n.props.value), icon: toImage(n.props.icon) });
  const items = node.children.filter((n) => n.kind === "Dropdown.Item").map(choice);
  const sections = node.children.filter((n) => n.kind === "Dropdown.Section").map((n) => ({ title: text(n.props.title), items: n.children.map(choice) }));
  const all = items.concat(...sections.map((s) => s.items));
  const set = [p.value, root.announced, p.defaultValue].find((v) => v !== undefined && v !== null && all.some((c) => c.value === v));
  data.dropdown = { tooltip: text(p.tooltip), items, sections: sections.length ? sections : undefined, value: set, storeValue: p.storeValue === true || undefined };
  view.dropdown = { first: set !== undefined ? set : all.length ? all[0].value : null, onChange: p.onChange || null };
}

function row(node: Node, root: Root, view: View, used: Set<string>, grid: boolean, showsDetail: boolean): any {
  const p = node.props;
  const base = String(p.id || node.key || "item-" + (used.size + 1));
  let id = base;
  for (let n = 2; used.has(id); n++) id = base + "-" + n;
  used.add(id);
  const title = valued(p.title), subtitle = valued(p.subtitle);
  const picture = grid ? p.content : p.icon;
  const icon = picture && typeof picture === "object" && picture.value !== undefined ? picture : { value: picture };
  const out: any = {
    id, title: String(title.value === undefined || title.value === null ? "" : title.value), subtitle: text(subtitle.value), icon: toImage(icon.value),
    keywords: p.keywords && p.keywords.length ? p.keywords.map(String) : undefined,
    tooltip: text(title.tooltip) || text(subtitle.tooltip) || text(icon.tooltip),
    quickLook: p.quickLook && p.quickLook.path ? String(p.quickLook.path) : undefined,
    actions: toActions(p.actions, panel(root, view, id)),
  };
  if (!grid && p.accessories) out.accessories = ([] as any[]).concat(...p.accessories.map(accessory));
  if (showsDetail && p.detail) {
    out.detail = toMarkdown(p.detail.props.markdown);
    out.metadata = metadata(p.detail.props.metadata);
  }
  return out;
}

/** Blood Type draws one of text, date and tag to an accessory, so one with several becomes several. */
function accessory(a: any): any[] {
  if (!a) return [];
  const out: any[] = [];
  const parts: [string, any][] = [["text", a.text], ["date", a.date], ["tag", a.tag]];
  for (const [kind, given] of parts) {
    const { value, color } = given && typeof given === "object" && !(given instanceof Date) ? given : { value: given, color: undefined };
    if (value === undefined || value === null || value === "") continue;
    const at = value instanceof Date ? value.getTime() : null;
    out.push(at === null ? { [kind === "date" ? "text" : kind]: String(value), color: toColor(color) } : { date: at, color: toColor(color) });
  }
  const icon = toImage(a.icon);
  if (icon) {
    if (out.length) out[0].icon = icon;
    else out.push({ icon });
  }
  if (a.tooltip) for (const one of out) one.tooltip = String(a.tooltip);
  return out;
}

function metadata(node: any): any[] | undefined {
  if (!node || !node.children) return undefined;
  const out: any[] = [];
  for (const n of node.children) {
    const p = n.props, title = text(p.title);
    if (n.kind === "Metadata.Separator") out.push({ type: "separator" });
    else if (n.kind === "Metadata.Link") out.push({ type: "link", title, text: text(p.text), url: String(p.target) });
    else if (n.kind === "Metadata.TagList") {
      out.push({ type: "tags", title, tags: n.children.map((t: Node) => ({ text: String(t.props.text === undefined ? "" : t.props.text), color: toColor(t.props.color), icon: toImage(t.props.icon) })) });
    } else if (n.kind === "Metadata.Label") {
      const label = p.text && typeof p.text === "object" ? p.text : { value: p.text };
      out.push({ type: "label", title, text: label.value === undefined || label.value === null ? undefined : String(label.value), color: toColor(label.color), icon: toImage(p.icon) });
    }
  }
  return out.length ? out : undefined;
}

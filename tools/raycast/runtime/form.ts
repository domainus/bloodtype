// `Form`'s fields. Blood Type's hold JSON and its choices are plain titles, so each field says
// how a value crosses over in both directions.
import type { Node } from "./react";

export interface Field {
  /** Its author passes `value`; otherwise the field keeps what the user puts in it. */
  controlled: boolean;
  onChange: ((value: any) => void) | null;
  read: (value: any) => any;
}

const same = (v: any) => v;
const text = (v: any): string | undefined => (v === null || v === undefined || v === "" ? undefined : String(v));
const two = (n: number): string => String(n).padStart(2, "0");

function day(d: Date): string { return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`; }

/** Titles for a field's choices, each one unique, and the way back to their values. */
function choices(nodes: Node[], item: string): { options: string[]; titleOf: (v: any) => string | undefined; valueOf: (t: any) => any } {
  const all: { title: string; value: string }[] = [];
  const visit = (list: Node[]) => {
    for (const n of list) {
      if (n.kind !== item) { visit(n.children); continue; }
      const value = String(n.props.value), title = String(n.props.title);
      all.push({ value, title: all.some((c) => c.title === title) ? `${title} (${value})` : title });
    }
  };
  visit(nodes);
  return {
    options: all.map((c) => c.title),
    titleOf: (v) => { const c = all.find((x) => x.value === v); return c && c.title; },
    valueOf: (t) => { const c = all.find((x) => x.title === t); return c ? c.value : t; },
  };
}

const PLAIN: Record<string, string> = { "Form.TextField": "text", "Form.TextArea": "textarea", "Form.PasswordField": "password" };

function convert(node: Node): { spec: any; write: (v: any) => any; read: (v: any) => any } | null {
  const p = node.props;
  if (PLAIN[node.kind]) return { spec: { type: PLAIN[node.kind], placeholder: text(p.placeholder) }, write: (v) => String(v === null ? "" : v), read: same };
  switch (node.kind) {
    case "Form.Checkbox": return { spec: { type: "checkbox", placeholder: text(p.label) }, write: (v) => v === true, read: same };
    case "Dropdown": {
      const c = choices(node.children, "Dropdown.Item");
      return { spec: { type: "dropdown", options: c.options }, write: c.titleOf, read: c.valueOf };
    }
    case "Form.TagPicker": {
      const c = choices(node.children, "Form.TagPicker.Item");
      return { spec: { type: "tags", options: c.options }, write: (v) => (v || []).map(c.titleOf).filter(Boolean), read: (v) => (v || []).map(c.valueOf) };
    }
    case "Form.DatePicker": {
      const whole = p.type === "date";
      return {
        spec: { type: whole ? "date" : "datetime" },
        write: (v) => (!v ? "" : whole ? day(new Date(v)) : new Date(v).toISOString().replace(/\.\d+Z$/, "+00:00")),
        read: (v) => (!v ? null : new Date(whole ? v + "T00:00:00" : v)),
      };
    }
    case "Form.FilePicker": {
      const folders = p.canChooseDirectories === true && p.canChooseFiles === false;
      return { spec: { type: folders ? "folder" : "file", multiple: p.allowMultipleSelection !== false }, write: (v) => v || [], read: (v) => v || [] };
    }
    default: return null;
  }
}

export function toFields(nodes: Node[], into: Map<string, Field>): any[] {
  const out: any[] = [];
  nodes.forEach((node, i) => {
    const p = node.props;
    if (node.kind === "Form.Separator") { out.push({ id: "separator-" + i, type: "separator" }); return; }
    if (node.kind === "Form.Description") { out.push({ id: "description-" + i, type: "description", title: text(p.title), text: String(p.text || "") }); return; }
    const how = convert(node);
    if (!how) return;
    const id = String(p.id);
    into.set(id, { controlled: p.value !== undefined, onChange: p.onChange || null, read: how.read });
    const given = p.value !== undefined ? p.value : p.defaultValue;
    out.push(Object.assign({ id, title: text(p.title) }, how.spec, {
      value: given === undefined ? undefined : how.write(given), error: text(p.error), info: text(p.info),
      storeValue: p.storeValue === true || undefined, autoFocus: p.autoFocus === true || undefined,
    }));
  });
  return out;
}

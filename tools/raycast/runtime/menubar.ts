// `MenuBarExtra` as a list: root search opens what Raycast drops down from the menu bar, and Enter does
// what a click does. The command's setting puts the same rows in the menu bar itself (`toBar`).
import { MENU } from "./register";
import { component, createContext, createElement, Fragment, useContext } from "./react";

const List = component("List"), Row = component("List.Item"), Rows = component("List.Section"), Empty = component("List.EmptyView");
const Panel = component("ActionPanel"), Action = component("Action");

/** Where an item is: a list's sections hold only rows, so what is nested in one lies flat. */
const Place = createContext({ section: false, submenu: "" });

function Item(props: any): any {
  const { submenu } = useContext(Place);
  const act = (item: any, title: string) => createElement(Action, { title, icon: item.icon, shortcut: item.shortcut, onAction: () => item.onAction({ type: "left-click" }) });
  const other = props.alternate && props.alternate.props;
  const actions = props.onAction && createElement(Panel, null, act(props, "Run"), other && other.onAction ? act(other, String(other.title)) : null);
  return createElement(Row, {
    title: props.title, subtitle: props.subtitle, icon: props.icon, actions, keywords: submenu ? [submenu] : undefined,
    accessories: submenu ? [{ text: submenu, tooltip: props.tooltip }] : undefined,
  });
}

function Section(props: any): any {
  const place = useContext(Place);
  const inner = createElement(Place.Provider, { value: { section: true, submenu: place.submenu } }, props.children);
  return place.section ? inner : createElement(Rows, { title: props.title }, inner);
}

function Submenu(props: any): any {
  const place = useContext(Place), title = String(props.title);
  const inner = createElement(Place.Provider, { value: { section: true, submenu: place.submenu ? `${place.submenu} › ${title}` : title } }, props.children);
  return place.section ? inner : createElement(Rows, { title }, inner);
}

/** What stands in the bar, from the menu drawn last. */
let face: { title?: string; tooltip?: string } = {};

function Bar(props: any): any {
  face = { title: props.title ? String(props.title) : undefined, tooltip: props.tooltip ? String(props.tooltip) : undefined };
  return createElement(List, { isLoading: props.isLoading, navigationTitle: props.title || props.tooltip },
    createElement(Fragment, null, props.children), createElement(Empty, { title: props.isLoading ? "Loading…" : "Nothing Here Now" }));
}

export const MenuBarExtra = Object.assign(Bar, { Item, Section, Submenu, Separator: () => null });

/** The list of command `name` as an item of the menu bar. A row says which row of the list it is. */
export function toBar(name: string, title: string, data: any, icon: any): any {
  const row = (r: any) => {
    const inside = (r.accessories || []).map((a: any) => a.text).find(Boolean);
    const words = [inside ? `${inside} › ${r.title}` : r.title, r.subtitle].filter(Boolean).join("  ");
    const action = r.actions && r.actions[0];
    return action ? { title: words, command: MENU, context: { command: name, item: r.id, action: action.id } } : { title: words };
  };
  const rows = (data.items || []).map(row);
  for (const s of data.sections || []) {
    if (rows.length) rows.push({ type: "separator" });
    if (s.title) rows.push({ type: "header", title: s.title });
    rows.push(...s.items.map(row));
  }
  const picture = icon && icon.asset ? { asset: icon.asset } : undefined;
  // With nothing else to show, the command's name stands there.
  return { id: name, title: face.title || (picture ? undefined : title), tooltip: face.tooltip || title, icon: picture, rows };
}

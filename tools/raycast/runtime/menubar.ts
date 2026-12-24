// `MenuBarExtra` as a list: Blood Type has no menu bar of its own, so root search opens what
// Raycast would drop down from there, and Enter does what a click does.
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

function Bar(props: any): any {
  return createElement(List, { isLoading: props.isLoading, navigationTitle: props.title || props.tooltip },
    createElement(Fragment, null, props.children), createElement(Empty, { title: props.isLoading ? "Loading…" : "Nothing Here Now" }));
}

export const MenuBarExtra = Object.assign(Bar, { Item, Section, Submenu, Separator: () => null });

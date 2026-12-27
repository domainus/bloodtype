// `@raycast/api`. A name an extension imports that isn't exported here fails when it is used
// (unsupported.ts), and the build says so.
import * as host from "./host";
import * as screens from "./screens";
import { appOf, openTarget } from "./actions";
import { component } from "./react";
import { Alert, Toast } from "./feedback";
import { LocalStorage } from "./storage";
import { AI } from "./ai";
import { ASSETS } from "./images";
import { copy, paste } from "./clipboard";
import { BrowserExtension } from "./windows";

export { Icon } from "./icons";
export { Color } from "./images";
export { confirmAlert, showHUD, showToast } from "./feedback";
export { Cache } from "./storage";
export { Alert, LocalStorage, Toast };
export { MenuBarExtra } from "./menubar";
export { Widget } from "./widget";
export { OAuth } from "./oauth";
export { WindowManagement } from "./windows";
export { AI, BrowserExtension };

// ---- components

const Metadata = component("Metadata", {
  Label: component("Metadata.Label"), Link: component("Metadata.Link"), Separator: component("Metadata.Separator"),
  TagList: component("Metadata.TagList", { Item: component("Metadata.TagList.Item") }),
});
const Dropdown = component("Dropdown", { Item: component("Dropdown.Item"), Section: component("Dropdown.Section") });

export const List = component("List", {
  Item: component("List.Item", { Detail: component("List.Item.Detail", { Metadata }) }),
  Section: component("List.Section"), EmptyView: component("List.EmptyView"), Dropdown,
});
export const Grid = component("Grid", {
  Item: component("Grid.Item"), Section: component("Grid.Section"), EmptyView: component("Grid.EmptyView"), Dropdown,
  Fit: { Contain: "contain", Fill: "fill" }, Inset: { Zero: "none", Small: "small", Medium: "medium", Large: "large" }, ItemSize: { Small: "small", Medium: "medium", Large: "large" },
});
export const Detail = component("Detail", { Metadata });
const DatePicker = component("Form.DatePicker", { Type: { Date: "date", DateTime: "datetime" }, isFullDay });
export const Form = component("Form", {
  TextField: component("Form.TextField"), TextArea: component("Form.TextArea"), PasswordField: component("Form.PasswordField"),
  Checkbox: component("Form.Checkbox"), DatePicker, Dropdown, TagPicker: component("Form.TagPicker", { Item: component("Form.TagPicker.Item") }),
  FilePicker: component("Form.FilePicker"), Description: component("Form.Description"), Separator: component("Form.Separator"), LinkAccessory: component("Form.LinkAccessory"),
});
export const ActionPanel = component("ActionPanel", { Section: component("ActionPanel.Section"), Submenu: component("ActionPanel.Submenu"), Item: component("Action") });
export const Action = component("Action", {
  Style: { Regular: "regular", Destructive: "destructive" },
  CopyToClipboard: component("Action.CopyToClipboard"), Paste: component("Action.Paste"), Open: component("Action.Open"),
  OpenInBrowser: component("Action.OpenInBrowser"), OpenWith: component("Action.OpenWith"),
  ShowInFinder: component("Action.ShowInFinder"), RevealInFinder: component("Action.ShowInFinder"), Trash: component("Action.Trash"),
  Push: component("Action.Push"), SubmitForm: component("Action.SubmitForm"), ToggleQuickLook: component("Action.ToggleQuickLook"),
  PickDate: component("Action.PickDate", { Type: { Date: "date", DateTime: "datetime" }, isFullDay }),
  CreateSnippet: component("Action.CreateSnippet"), CreateQuicklink: component("Action.CreateQuicklink"), InstallMCPServer: component("Action.InstallMCPServer"),
});
function isFullDay(d: Date | null | undefined): boolean { return !!d && d.getHours() === 0 && d.getMinutes() === 0 && d.getSeconds() === 0; }

export const Image = { Mask: { Circle: "circle", RoundedRectangle: "roundedRectangle" } };
const chord = (key: string, ...modifiers: string[]) => ({ modifiers, key });
export const Keyboard = { Shortcut: { Common: {
  Copy: chord("c", "cmd", "shift"), CopyDeeplink: chord("c", "cmd", "shift"), CopyName: chord("c", "cmd", "opt"), CopyPath: chord("c", "cmd", "ctrl"),
  Save: chord("s", "cmd"), Duplicate: chord("d", "cmd"), Edit: chord("e", "cmd"), MoveDown: chord("arrowDown", "cmd", "opt"), MoveUp: chord("arrowUp", "cmd", "opt"),
  New: chord("n", "cmd"), Open: chord("o", "cmd"), OpenWith: chord("o", "cmd", "shift"), Pin: chord(".", "cmd"), Refresh: chord("r", "cmd"),
  Remove: chord("x", "ctrl"), RemoveAll: chord("x", "ctrl", "shift"), ToggleQuickLook: chord("y", "cmd"),
} } };

// ---- navigation

export function useNavigation(): { push: (element: any, onPop?: () => void) => void; pop: () => void } {
  // The hook runs while its screen is being expanded, which is the screen `push` opens over.
  const root = screens.drawing;
  return { push: (element, onPop) => host.navigate(screens.push(element, root, onPop)), pop: () => host.navigate({ pop: true }) };
}
export const PopToRootType = { Default: "default", Immediate: "immediate", Suspended: "suspended" };
export async function popToRoot(options?: { clearSearchBar?: boolean }): Promise<void> { host.navigate({ popToRoot: true, clearSearchBar: !options || options.clearSearchBar !== false }); }
export async function closeMainWindow(options?: { clearRootSearch?: boolean }): Promise<void> {
  host.close();
  host.navigate({ close: true, clearSearchBar: options && options.clearRootSearch === true ? true : undefined });
}
export async function clearSearchBar(): Promise<void> { host.navigate({ clearSearchBar: true }); }

// ---- the computer

export async function open(target: string, app?: any): Promise<void> { return openTarget(String(target), appOf(app)); }
export async function showInFinder(path: string): Promise<void> { return host.call("Files", "Reveal", String(path)); }
/** `@vicinae/api` only: runs a program in a new terminal window, and waits for neither. */
export async function runInTerminal(args: string[], options: { workingDirectory?: string; hold?: boolean } = {}): Promise<void> {
  const held = options.hold ? ["sh", "-c", '"$@"; printf "\\n[Enter closes this window] "; read -r _', "sh"] : [];
  const ran = await host.call("Process", "Run", "sh", ["-c", 'command -v xdg-terminal-exec >/dev/null || exit 1; setsid xdg-terminal-exec "$@" >/dev/null 2>&1 </dev/null &', "sh", ...held, ...args.map(String)], options.workingDirectory ? { cwd: options.workingDirectory } : {});
  if (ran.status !== 0) throw new Error("runInTerminal needs xdg-terminal-exec, which Linux desktops have.");
}
export async function trash(path: any): Promise<void> { return host.call("Files", "Trash", Array.isArray(path) ? path.map(String) : String(path)); }

export const Clipboard = {
  copy,
  paste,
  clear: (): Promise<void> => host.call("Clipboard", "WriteText", ""),
  async readText(options?: { offset?: number }): Promise<string | undefined> {
    if (options && options.offset) throw new Error("Clipboard.readText: Blood Type reads only the latest copy (offset 0).");
    return (await host.call("Clipboard", "ReadText")) || undefined;
  },
  /** Only its text: a copied file or picture has none. */
  async read(options?: { offset?: number }): Promise<{ text: string }> { return { text: (await Clipboard.readText(options)) || "" }; },
};

export const getSelectedText = (): Promise<string> => host.call("Selection", "Get");
export async function getSelectedFinderItems(): Promise<{ path: string }[]> { return (await host.call("Selection", "Files")).map((path: string) => ({ path })); }

const application = (a: any) => ({ name: a.name, path: a.path || "", bundleId: a.bundleId || undefined });
export async function getFrontmostApplication(): Promise<any> {
  const front = await host.call("Apps", "Frontmost");
  if (!front) throw new Error("No app was in front when Blood Type opened");
  return application(front);
}
export async function getRunningApplications(): Promise<any[]> { return (await host.call("Apps", "Running")).map(application); }
/** Blood Type knows an app by its bundle id, or by its path where it has none. */
export async function getApplications(): Promise<any[]> {
  const reply = await host.call("BloodType", "Run", "actions", { prefix: "app:" });
  return (reply.items || []).map((i: any) => {
    const key = String(i.action).slice(4);
    return { name: i.title, path: i.path || (key.startsWith("/") ? key : ""), bundleId: key.startsWith("/") ? undefined : key };
  });
}

// ---- the extension

export const LaunchType = { UserInitiated: "userInitiated", Background: "background" };
export const getPreferenceValues = (): any => host.preferences();
export const environment = {
  get appearance(): string { return host.service("Environment").Get().appearance || "dark"; },
  get theme(): string { return environment.appearance; },
  get supportPath(): string { return host.service("Environment").Get().supportPath || ""; },
  get raycastVersion(): string { return "1.100.0"; },
  get bloodtypeVersion(): string { return host.service("Environment").Get().bloodtypeVersion || ""; },
  get extensionName(): string { return host.config.name; },
  get ownerOrAuthorName(): string { return host.config.owner; },
  get commandName(): string { return host.command ? host.command.name : ""; },
  get commandMode(): string { return host.command ? host.command.mode : "view"; },
  get entryPointName(): string { return environment.commandName; },
  get entryPointMode(): string { return environment.commandMode; },
  entryPointType: "command",
  get launchType(): string { return host.launchType; },
  assetsPath: ASSETS,
  textSize: "medium",
  isDevelopment: false,
  supportsANSI: false,
  canAccess: (api: any): boolean => !!api,
};

export async function launchCommand(options: any): Promise<void> {
  if (options.extensionName && options.extensionName !== host.config.name) throw new Error("launchCommand: only this extension's own commands can be launched in Blood Type.");
  await host.call("BloodType", "Run", "run", { action: `plugin:${host.config.id}.${options.name}`, arguments: options.arguments || {}, context: options.context });
}
export async function updateCommandMetadata(): Promise<void> { host.warnOnce("updateCommandMetadata does nothing: a Blood Type command's subtitle is fixed."); }
const settings = async (): Promise<void> => { await host.call("BloodType", "Run", "settings.open", { tab: "extensions" }); };
export { settings as openExtensionPreferences, settings as openCommandPreferences };
export function captureException(e: any): void { host.warn(host.describe(e)); }
export function captureMemorySnapshot(): void {}

export async function getDefaultApplication(_path: string): Promise<any> { throw new Error("Blood Type can't tell which app opens a file"); }

// ---- names Raycast has kept from its first versions

export { copy as copyTextToClipboard, paste as pasteText };
export const clearClipboard = Clipboard.clear;
export const { getItem: getLocalStorageItem, setItem: setLocalStorageItem, removeItem: removeLocalStorageItem, allItems: allLocalStorageItems, clear: clearLocalStorage } = LocalStorage;
export const ActionPanelItem = Action, ActionPanelSection = ActionPanel.Section, ActionPanelSubmenu = ActionPanel.Submenu, ListItem = List.Item, ListSection = List.Section;
export const CopyToClipboardAction = Action.CopyToClipboard, OpenAction = Action.Open, OpenInBrowserAction = Action.OpenInBrowser, OpenWithAction = Action.OpenWith, PasteAction = Action.Paste;
export const PushAction = Action.Push, ShowInFinderAction = Action.ShowInFinder, SubmitFormAction = Action.SubmitForm;
export const FormTextField = Form.TextField, FormTextArea = Form.TextArea, FormCheckbox = Form.Checkbox, FormDatePicker = Form.DatePicker, FormDropdown = Form.Dropdown, FormDropdownItem = Form.Dropdown.Item;
export const FormDropdownSection = Form.Dropdown.Section, FormTagPicker = Form.TagPicker, FormTagPickerItem = Form.TagPicker.Item, FormSeparator = Form.Separator;
export const ToastStyle = Toast.Style, AlertActionStyle = Alert.ActionStyle, ImageMask = Image.Mask;

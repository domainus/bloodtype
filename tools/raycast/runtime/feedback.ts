// Toasts, the HUD and alerts.
import * as host from "./host";
import { toShortcut } from "./actions";

const STYLES: Record<string, string> = { SUCCESS: "success", FAILURE: "failure", ANIMATED: "animated" };
let next = 1;

/** Raycast's `Toast`: changing a property of one that shows changes it on screen. */
export class Toast {
  static Style = { Success: "SUCCESS", Failure: "FAILURE", Animated: "ANIMATED" };
  id = "toast-" + next++;
  given: any;
  showing = false;
  queued = false;
  constructor(options: any) { this.given = Object.assign({}, options); }

  get title(): string { return this.given.title; }
  set title(v: string) { this.change("title", v); }
  get message(): string | undefined { return this.given.message; }
  set message(v: string | undefined) { this.change("message", v); }
  get style(): string { return this.given.style; }
  set style(v: string) { this.change("style", v); }
  get primaryAction(): any { return this.given.primaryAction; }
  set primaryAction(v: any) { this.change("primaryAction", v); }
  get secondaryAction(): any { return this.given.secondaryAction; }
  set secondaryAction(v: any) { this.change("secondaryAction", v); }

  /** Several changes in one go show once. */
  change(key: string, value: any): void {
    this.given[key] = value;
    if (!this.showing || this.queued) return;
    this.queued = true;
    Promise.resolve().then(() => {
      this.queued = false;
      if (this.showing) this.show();
    });
  }

  async show(): Promise<void> {
    const { title, message, style, primaryAction, secondaryAction } = this.given;
    const words = message ? `${title}: ${message}` : String(title);
    this.showing = true;
    // Raycast shows a toast as a HUD while its window is closed.
    if (host.closed) {
      if (style !== Toast.Style.Animated) host.service("HUD").Show(words);
      return;
    }
    const running = host.session();
    if (running) running.toast = style === Toast.Style.Animated ? null : words;
    const button = (id: string, a: any) => (a && a.title ? { id, title: String(a.title), shortcut: toShortcut(a.shortcut) } : undefined);
    // Its promise settles only once the toast is gone, so nothing waits for it.
    host.service("Toast").Show({
      id: this.id, title: String(title), message: message ? String(message) : undefined, style: STYLES[style] || "success",
      primaryAction: button("primary", primaryAction), secondaryAction: button("secondary", secondaryAction),
    }).then((pressed: string | null) => {
      const action = pressed === "primary" ? primaryAction : pressed === "secondary" ? secondaryAction : null;
      if (action && action.onAction) return action.onAction(this);
    }).catch((e: any) => host.warn("Toast: " + host.describe(e)));
  }

  async hide(): Promise<void> {
    this.showing = false;
    const running = host.session();
    if (running) running.toast = null;
    host.service("Toast").Hide(this.id);
  }
}

/** `showToast(options)`, or the older `showToast(style, title, message)`. */
export async function showToast(options: any, title?: string, message?: string): Promise<Toast> {
  const toast = new Toast(typeof options === "string" ? { style: options, title, message } : options);
  await toast.show();
  return toast;
}

export async function showHUD(title: string): Promise<void> {
  const running = host.session();
  if (running) running.toast = null;
  host.close();
  host.service("HUD").Show(String(title));
}

export const Alert = { ActionStyle: { Default: "default", Destructive: "destructive", Cancel: "cancel" } };

export async function confirmAlert(options: any): Promise<boolean> {
  const { title, message, primaryAction, dismissAction } = options;
  const button = (a: any) => (a ? { title: String(a.title), style: a.style === "destructive" ? "destructive" : "default" } : undefined);
  const yes = await host.ask("Alert", "Confirm", { title: String(title), message: message ? String(message) : undefined, primaryAction: button(primaryAction), dismissAction: button(dismissAction) });
  const picked = yes ? primaryAction : dismissAction;
  if (picked && picked.onAction) await picked.onAction();
  return yes === true;
}

# Web pages

Blood Type can list your browser's tabs, read a page and use one for you. It does this through its own
browser extension. Nothing can touch a page until you turn this on, and every use asks you first.

It works with Chromium browsers (Ardia, Chrome, Chromium, Brave, Edge, Vivaldi, Opera, Arc, Dia, Ask, Comet, Helium, Thorium)
and with Firefox, LibreWolf and, on macOS, Zen. Safari is left out:
its extensions must be part of a signed app made with Xcode.

## Connect a browser

1. Run **Connect a Browser** and press ↵ on your browser. Blood Type writes a small file that lets this browser, and only
   Blood Type's extension in it, start `bloodtype browser-host`. No file is written before you pick a browser.
2. Follow the steps shown. They tell you how to load the extension from Blood Type's data folder.
3. Pick **Turn On…** in the same list and say yes.

**Disconnect** takes the file away again. From a terminal: `bloodtype browser`, `browser connect chrome`,
`browser disconnect chrome`, `browser on` (which asks in Blood Type's window), `browser off` and `browser stop`.

**Firefox** forgets an extension that Mozilla hasn't signed when it quits. Load it again after each start, or use
Firefox Developer Edition with `xpinstall.signatures.required` set to `false`.

### A browser from Flatpak

A Flatpak browser runs in a sandbox and can't start a program outside of it. Blood Type can put its files in the
browser's own folder, but the browser also needs this permission:

```sh
flatpak override --user --talk-name=org.freedesktop.Flatpak com.google.Chrome
```

**This opens the browser's sandbox.** The browser, and whatever breaks into it, can then run any program as you. Blood
Type shows the command with this warning and never runs it. A browser that is no Flatpak needs none of this. To take the
permission back, use `--no-talk-name` in place of `--talk-name`.

## What you can do

- **Ask Quick AI** about the page in front, or let it do something: "Fill in my address here". It gets the tools
  `browser_tabs`, `browser_read` and `browser_control`.
- **Ask About This Page** adds the page you look at to the question you are writing. You ran it, so it doesn't ask.
- **`{browser-tab}`** in an AI command stands for the page. `{browser-tab format="text" selector="main"}` takes a part.
- **Search Open Tabs** lists the tabs of Firefox, and on Linux of every connected browser.
- **Plugins** use `ctx.GetService("Browser")` with the permission `browser`, Raycast extensions `BrowserExtension`.

## The rules

| | |
|---|---|
| Off at first | Nothing is asked of the browser until you turn web pages on. |
| Each use asks | The question is in Blood Type's window and names the site. Reading and using are two questions. |
| For one task | A chat's permission is for one tab and ends with its answer. A plugin's ends after five minutes without use. Both end when the tab goes to another site, and on **Stop**. |
| You see it | The page has a bar, "Blood Type is using this tab", with **Stop**. |
| Sending, buying, posting, deleting | Asked again each time. The extension looks at the button, and so does Blood Type. The model has no say in it. |
| Passwords, codes and payment | These fields are never read or filled. |
| Never | Browser pages (`chrome://`), files, other extensions' pages. Private windows. |
| Programs | The command line, MCP clients and plugins can't answer the question. There is no command that reads a page. |
| What a page says | Goes to the model marked as page content. It can't give a permission. |

Whether a button sends or deletes something is told from its words and its form. A page can lie about both. Watch what
happens on a site you don't trust.

## How it works

```mermaid
flowchart LR
  EXT["The extension<br/>background.js, page.js"] <-->|native messaging| HOST["bloodtype browser-host<br/>started by the browser"]
  HOST <-->|the control socket| APP["Blood Type<br/>app/browser.blood"]
  APP --> RULES["libs/browser/leases.blood<br/>who may do what"]
```

There is no network port and no pairing code. The file from step 1 names one extension id, which the public `key` in
`manifest.json` fixes. The browser starts the host only for that id.

`libs/browser/leases.blood` is a state machine without side effects. It decides everything in the table above, and a test
goes through every short history of it. `browser-extension/` is plain JavaScript with no build step.

```sh
blood test libs/browser
bun test browser-extension
BLOODTYPE=path/to/bloodtype CHROME=path/to/chrome bun browser-extension/test/chrome.mjs
```

The last one starts a headless Chrome with a profile of its own. It isn't part of the other checks.

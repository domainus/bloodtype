# Raycast extensions

`tools/raycast` turns the source folder of a [Raycast extension](https://developers.raycast.com) into
an ordinary Blood Type plugin: a `plugin.toml`, one CommonJS `init.js` and the extension's assets.
The plugin runs in the same sandbox, with the same permissions, as one written by hand
([writing a plugin](writing-a-plugin.md)).

It is for reusing an extension, not for running every one unchanged. An extension that draws lists,
grids, details and forms from web requests or command-line programs usually works. One that needs
native modules, Raycast's own accounts or synchronous Node calls doesn't.

```mermaid
flowchart LR
  SRC["package.json<br/>src/*.tsx, assets/"] -->|"cli.ts build"| OUT["plugin.toml<br/>init.js, assets/"]
  SHIM["runtime/: React, @raycast/api,<br/>@raycast/utils, Node shims"] -->|bundled in| OUT
  OUT -->|"copy to plugins/&lt;id&gt;/"| APP["Blood Type"]
```

## Build one

You need [Bun](https://bun.sh) and this repository. Blood Type itself needs neither to run the result.

```sh
bun tools/raycast/cli.ts check path/to/extension
bun tools/raycast/cli.ts build path/to/extension --out build/raycast/my-extension
```

| Option | |
|---|---|
| `--out DIR` | Where `build` writes. It replaces a folder it wrote before, and refuses any other that isn't empty. |
| `--id ID` | The plugin's id. Without it: `name` in `package.json`, as kebab-case. |
| `--permission NAME` | Adds a [permission](api.md#permissions). Give it once for each. |
| `--force` | Writes into a folder that holds other files. Files it doesn't write stay. |

`check` does the same work and writes nothing. Errors and warnings go to stderr. The exit code is 0
when the plugin was built (even with warnings), 1 when the extension can't be translated, and 2 for
a wrong command line. Nothing is written after an error.

If the extension uses npm packages, install them in its folder first. Installing can run the
packages' scripts, so use `bun install --ignore-scripts` for an extension you don't know.

## Install the result

Copy the folder to your plugins. Its name must be the plugin's id.

| | Your plugins |
|---|---|
| Linux | `~/.config/bloodtype/plugins/<id>/` |
| macOS | `~/Library/Application Support/Blood Type/plugins/<id>/` |

```sh
cp -R build/raycast/my-extension ~/.config/bloodtype/plugins/my-extension
bloodtype plugins list
```

Blood Type sees the new folder and starts the plugin. `bloodtype plugins reload` does it by hand, and
`bloodtype plugins log ID` shows what went wrong.

`bloodtype plugins save ID DIR` works too, but it sends only `.js`, `.toml`, `.json` and `.md` files.
The images in `assets/` are left out, so use it only for an extension that has none.

## The manifest

| `package.json` | In Blood Type |
|---|---|
| `name`, `title`, `description`, `version` | `plugin.toml` (`version` is `1.0.0` when there is none) |
| `icon`, and a command's own `icon` | the command's icon, with its `@dark` twin; an SVG file isn't drawn |
| a `view` command | a view that root search opens |
| a `view` command with `arguments` | a command that asks for them, then opens a hidden view |
| a `no-view` command | a command; the last toast it shows becomes a HUD, since the launcher closes |
| `interval` on a `no-view` command | a background task as well |
| a `menu-bar` command, `tools`, `widgets` | skipped, with a warning |
| `arguments` | `text`, `password` and `dropdown`, three at most |
| `preferences` | `textfield`, `password` (a secret), `checkbox`, `dropdown`; `file`, `directory` and `appPicker` become text fields |
| `bloodtype.permissions` | Blood Type's own addition: a list of permissions, as with `--permission` |

A command's entry is `src/<name>.tsx`, `.ts`, `.jsx` or `.js`, or `src/<name>/index` with one of
those. A command doesn't start while a required preference is empty: its error says which one to set
in Settings → Extensions.

## What works

An import that isn't listed here fails the build and is named, so nothing is missing without notice.

**React:** function and class components, error boundaries, fragments, context, `memo`, `forwardRef`,
`lazy` and `Suspense`, `use`, `cache` (which only calls through, as outside of a server), and the hooks
`useState`, `useReducer`, `useEffect`, `useLayoutEffect`, `useMemo`, `useCallback`, `useRef`,
`useContext` and the other small ones. There is no DOM. Every render draws the whole tree, so
`shouldComponentUpdate`, `PureComponent` and `memo` skip nothing, and `getSnapshotBeforeUpdate` isn't called.

**`@raycast/api`:**

| | |
|---|---|
| Views | `List`, `Grid`, `Detail`, `Form`, with sections, dropdowns, empty views, metadata, accessories, pagination and every form field |
| `ActionPanel` | sections, and submenus one level deep |
| `Action` | `CopyToClipboard`, `Paste`, `Open`, `OpenInBrowser`, `OpenWith`, `ShowInFinder`, `Trash`, `Push`, `SubmitForm`, `PickDate`, `ToggleQuickLook`, `CreateSnippet`, `CreateQuicklink`, and your own `onAction` |
| Navigation | `useNavigation`, `popToRoot`, `closeMainWindow`, `clearSearchBar`, `launchCommand` (this extension's commands) |
| Feedback | `showToast`, `Toast`, `showHUD`, `confirmAlert` |
| Data | `LocalStorage`, `Cache`, `getPreferenceValues`, `environment` |
| The computer | `Clipboard`, `open`, `showInFinder`, `trash`, `getSelectedText`, `getSelectedFinderItems`, `getApplications`, `getRunningApplications`, `getFrontmostApplication` |
| AI | `AI.ask`: the whole answer at once, from Quick AI and the model it uses |
| Looks | `Icon`, `Color`, `Image`, `Keyboard.Shortcut.Common` |

**`@raycast/utils`:** `usePromise`, `useCachedPromise`, `useFetch`, `useExec`, `useCachedState`,
`useLocalStorage`, `useForm`, `FormValidation`, `useFrecencySorting`, `showFailureToast`,
`showSuccessToast`, `getFavicon`, `getAvatarIcon`, `getProgressIcon`, `runAppleScript` (macOS only).

**Node and the web:** `fetch` (also as `node-fetch` and `cross-fetch`) with text bodies, timers and
`AbortController`; `path`, `os`, `url`, `util`, `events`, `buffer`, `process`, `timers`,
`querystring`, `string_decoder`; `crypto` for random values and `md5`, `sha1`, `sha256` hashes and
HMACs; `child_process` (`exec`, `execFile`, `spawn`) and the asynchronous half of `fs`, which both
run programs and so need `process`. So does `process.kill`, which sends its signal but can't say
whether a program runs (signal 0); a failure goes to the log.

## Permissions

The build reads the extension's own source and lists what it seems to use: `Clipboard.copy` gives
`clipboard.write`, `child_process` gives `process`, and a request to `https://api.example.com` gives
`net:api.example.com`. What the npm packages it bundles seem to use is only a warning, with the
`--permission` to add if the extension needs it: much of a package may never run. A host that is
computed can't be known, so add it the same way. The build prints the list, and `plugin.toml` holds it.

A call without its permission is refused, and the error names the permission.

## Limits

- **npm packages aren't guaranteed.** One in plain JavaScript is bundled. One that needs a native
  module, a Node module that isn't listed above, `Proxy`, `Intl` or private `#members` won't work.
  Some of these stop the build; others show only when the code runs.
- **A build that succeeds isn't proof.** Psychoscript is stricter than Node in places a bundler can't
  see. Run each command once, and read `bloodtype plugins log ID`.
- **Swift and Rust** (`swift:` and `rust:` imports) can't come along. The build names each one.
- **Nothing synchronous reaches the computer.** `readFileSync`, `existsSync`, `execSync` and the like
  throw. The build warns when the source calls one.
- **Icons are Lucide's**, the nearest one to each of Raycast's. SVG files and `data:` images show a
  plain picture icon.
- **`environment.assetsPath`** isn't a real path. It works in images and Markdown, not with `fs`.
- **`Toast`:** `showToast` answers at once, as Raycast's does, and not when the toast is gone.
- **Forms** run one submit action and Blood Type's built-in ones. Other actions with an `onAction` are
  left out, with a line in the plugin's log, and `onBlur` isn't called.
- **Slow data:** a render waits four seconds, then shows what it has. The rest of a list, grid or
  detail comes when it is ready, within a minute.
- **Navigation** works while an action, a submit or a `no-view` command runs. An action has ten
  seconds; its code goes on after that, but can't move the launcher.
- **A pushed screen** doesn't get the React context of the one below it.
- **`fetch`** has no streams and no binary bodies.
- **Times** are in UTC, the sandbox's own time zone, and `toLocaleString` follows no locale.
- **Not there:** `MenuBarExtra`, `OAuth`, `BrowserExtension`, `WindowManagement`, AI tools, `useAI`,
  `useSQL`, `useStreamJSON`, `withAccessToken`.
- On Linux an extension still has to suit Linux: AppleScript, `/Applications` and macOS programs
  aren't there.

## Safety

An extension is someone else's code, and translating it doesn't make it safe.

- Building reads the extension and bundles it. It doesn't run it or its packages.
- The plugin runs in Blood Type's sandbox and reaches the computer only through services that check
  the permissions in `plugin.toml`. Read that list before you install.
- `process` lets a plugin run any program as you, which undoes the sandbox. `fs` and `child_process`
  both ask for it. Install such a plugin only if you trust its author.
- Password preferences go to the system's keychain. `LocalStorage` and `Cache` are plain JSON on disk.
- Check the extension's licence before you share a translated copy.

## Working on the translator

| | |
|---|---|
| `cli.ts`, `src/` | the command line, the manifest, permissions, the bundle and its checks |
| `runtime/` | what is bundled in: a small React, the Raycast API and the Node shims |
| `fixtures/hello-raycast/` | a sample extension and, in `dist/`, the plugin built from it |
| `test/` | tests in Bun, which run built plugins under Blood Type's own `resources/runtime.js` |
| `libs/plugins/raycast_generated_tests.blood` | runs `dist/` in Psychoscript, as the app does |

```sh
bun test tools/raycast
blood test libs/plugins
```

After a change to `src/`, `runtime/` or the fixture, build `dist/` again. A test fails while it is out
of date:

```sh
bun tools/raycast/cli.ts build tools/raycast/fixtures/hello-raycast --out tools/raycast/fixtures/hello-raycast/dist
```

Bun's own version changes the bundle too. `dist/` was built with Bun 1.4.5.

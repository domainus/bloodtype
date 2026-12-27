# Raycast extensions

`tools/raycast` turns the source folder of a [Raycast extension](https://developers.raycast.com) into
a Blood Type plugin: a `plugin.toml`, an `init.js` and the extension's assets. Most extensions work,
on macOS and on Linux, as long as what they talk to is there.

## Two ways to run

| | In the sandbox | In Bun |
|---|---|---|
| Where the code runs | in Blood Type's sandbox, as every plugin | in a [Bun](https://bun.sh) process beside Blood Type |
| What it can reach | what its permissions name | **everything you can**: your files, the network, other programs |
| Node | the few modules listed below | all of it, and native npm packages |
| Needs Bun to run | no | yes |

The build tries the sandbox first. It takes Bun when the extension doesn't fit: it needs a Node module the sandbox
hasn't got, runs programs or reads files (`process`), makes requests to a host that is computed, or brings an npm
package that Psychoscript can't run. Most popular extensions need Bun. `--way` picks one yourself.

```mermaid
flowchart LR
  SRC["package.json<br/>src/*.tsx, assets/"] -->|cli.ts build| WAY{"fits the<br/>sandbox?"}
  WAY -->|yes| ONE["init.js: the extension<br/>and the runtime"]
  WAY -->|no| TWO["init.js: a proxy<br/>raycast.bun/main.mjs: the extension<br/>and the runtime"]
  ONE --> APP["Blood Type"]
  TWO --> APP
```

In Bun, `init.js` is a small proxy. It registers the same commands, views and preferences, starts the process when one
is first used, and passes each call on as a line of JSON over the process's stdin and stdout. The process asks for
Blood Type's services the same way. It ends after five minutes without work, and with Blood Type. What the extension
prints goes to the plugin's log.

## From the launcher

**Raycast Store** lists and searches Raycast's extensions, and **Install** (⌘↵) does all of the steps below. It needs
[Bun](https://bun.sh) on the `PATH` of your login shell.

1. It downloads the extension's source from `github.com/raycast/extensions`, at the commit the store published.
2. It installs the npm packages without running their scripts, and builds the plugin.
3. It shows what the plugin asks to do. Nothing is installed until you agree.
4. It moves the plugin into your plugins as `raycast-<name>` and waits for it to start.

The question before the install says plainly when an extension runs outside the sandbox.

An extension that can't be translated isn't installed: the launcher says why, and the list marks it "Can't install"
until a new version comes out. A command that can't be built is left out while others can, with a warning. The filter
beside the search shows what is installed, with a tag where there is an update.

An installed extension keeps the translator's code it was built with. After an update of Blood Type, **Reinstall
Extension** on its page builds it again with the new one.

- Of 60 popular extensions tried on 24 December 2026, all 60 built: 4 for the sandbox and 56 for Bun. That a build
  succeeds doesn't mean that every command works.
- The list comes from the API that raycast.com itself uses. Raycast doesn't document it and may change it.
- GitHub allows 60 of the requests an install starts with each hour.

The code is `plugins/raycast-store` and `tools/raycast/store.ts`.

## Build one by hand

You need [Bun](https://bun.sh) and this repository. A result for the sandbox runs without either.

```sh
bun tools/raycast/cli.ts check path/to/extension
bun tools/raycast/cli.ts build path/to/extension --out build/raycast/my-extension
```

| Option | |
|---|---|
| `--out DIR` | Where `build` writes. It replaces a folder it wrote before, and refuses any other that isn't empty. |
| `--id ID` | The plugin's id. Without it: `name` in `package.json`, as kebab-case. |
| `--permission NAME` | Adds a [permission](api.md#permissions). Give it once for each. |
| `--way sandbox\|bun` | Builds only that way. `sandbox` fails, and says why, when the extension doesn't fit. |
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

## Vicinae's extensions

[Vicinae](https://vicinae.com) has the same API under the name `@vicinae/api`, and most of its extensions build the same way
from their source folder. For one of which only the built form is there (`~/.local/share/vicinae/extensions/<name>`),
make a folder with its `package.json` and `assets/`, and put its `.js` files into `src/`. `runInTerminal` works on Linux with
`xdg-terminal-exec`.

## The manifest

| `package.json` | In Blood Type |
|---|---|
| `name`, `title`, `description`, `version` | `plugin.toml` (`version` is `1.0.0` when there is none) |
| `icon`, and a command's own `icon` | the command's icon, with its `@dark` twin |
| a `view` command | a view that root search opens |
| a `view` command with `arguments` | a command that asks for them, then opens a hidden view |
| a `no-view` command | a command; the last toast it shows becomes a HUD, since the launcher closes |
| `interval` on a `no-view` command | a background task as well |
| a `menu-bar` command | a list that root search opens, with what the menu would hold; its setting **show in the menu bar** puts the same rows there, renewed at its `interval` |
| `tools`, and `ai.instructions` (here or in `ai.json`, `ai.yaml`) | tools for Quick AI, in a chat whose question names the extension: `@<plugin id>` |
| `widgets` | cards for root search, which you pick in Settings → Widgets |
| `arguments` | `text`, `password` and `dropdown`, three at most |
| `preferences` | `textfield`, `password` (a secret), `checkbox`, `dropdown`; `file`, `directory` and `appPicker` become text fields |
| `bloodtype.permissions` | Blood Type's own addition: a list of permissions, as with `--permission` |

A command's entry is `src/<name>.tsx`, `.ts`, `.jsx` or `.js`, or `src/<name>/index` with one of
those. A command doesn't start while a required preference is empty: its error says which one to set
in Settings → Extensions.

## What works

A name of `@raycast/api` or `@raycast/utils` that isn't listed here gives a warning when the extension is built, and
an error when it is used. The rest of the extension works.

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
| The computer | `Clipboard`, `open`, `showInFinder`, `trash`, `getSelectedText`, `getSelectedFinderItems`, `getApplications`, `getRunningApplications`, `getFrontmostApplication`, `WindowManagement` |
| AI | `AI.ask`: the whole answer at once, from Quick AI and the model it uses |
| Looks | `Icon`, `Color`, `Image`, `Keyboard.Shortcut.Common` |

**`@raycast/utils`:** `usePromise`, `useCachedPromise`, `useFetch`, `useExec`, `useCachedState`,
`useLocalStorage`, `useForm`, `FormValidation`, `useFrecencySorting`, `showFailureToast`,
`showSuccessToast`, `useAI`, `useSQL` and `executeSQL` (with the `sqlite3` program), `useStreamJSON`, `withCache`, `OAuthService`,
`withAccessToken`, `getAccessToken`, `createDeeplink`, `getFavicon`, `getAvatarIcon`, `getProgressIcon`, `runAppleScript` (macOS only).

**Node and the web, in the sandbox** (Bun has all of it): `fetch` (also as `node-fetch` and `cross-fetch`) with text bodies, timers and
`AbortController`; `path`, `os`, `url`, `util`, `events`, `buffer`, `process`, `timers`,
`querystring`, `string_decoder`; `crypto` for random values and `md5`, `sha1`, `sha256` hashes and
HMACs; `child_process` (`exec`, `execFile`, `spawn`) and the asynchronous half of `fs`, which both
run programs and so need `process`. So does `process.kill`, which sends its signal but can't say
whether a program runs (signal 0); a failure goes to the log.

## Signing in

Blood Type never uses Raycast's client ids or its sign-in servers. An extension that signs in to a service takes, in
this order:

1. its own token preference, when it has one;
2. a **<Service> Access Token** that you make on the service's site: GitHub, Linear, Notion, Slack, Asana, Todoist;
3. a **<Service> Client ID** of your own, for a sign-in in the browser: Spotify, Zoom, Google.

Jira's sign-in belongs to Raycast, so that one can't be used. The build adds the preference, and the extension's first screen says where to get the value. Tokens are kept in the
system's keychain. In Bun this covers `fetch`, `node-fetch` and `cross-fetch`; a package that sends the code exchange
of a sign-in another way isn't covered.

## Swift, Rust and native packages

- **Swift** (`swift:` imports) is built on a Mac during the install, after you agree, and needs Xcode or its command
  line tools. It can take five minutes. Without them, on Linux, or when it doesn't build, only the functions in Swift
  fail, and say why.
- **Rust** (`rust:` imports) is for Windows in Raycast. Those functions always fail.
- **Native npm packages** stay folders beside the program, in `raycast.bun/node_modules`. Their install scripts never
  run, so one that builds or downloads its native part then doesn't work: the build warns about it.

## Permissions

The build reads the extension's own source and lists what it seems to use: `Clipboard.copy` gives
`clipboard.write`, `child_process` gives `process`, and a request to `https://api.example.com` gives
`net:api.example.com`. What the npm packages it bundles seem to use is only a warning, with the
`--permission` to add if the extension needs it: much of a package may never run. A host that is
computed can't be known, so add it the same way. The build prints the list, and `plugin.toml` holds it.

An extension in Bun always has `process`, which is what lets it leave the sandbox, and lists no hosts: its requests
don't go through Blood Type.

A call without its permission is refused, and the error names the permission.

## Limits

In both:

- **A build that succeeds isn't proof.** Psychoscript is stricter than Node in places a bundler can't
  see. Run each command once, and read `bloodtype plugins log ID`.
- **Icons are Lucide's**, the nearest one to each of Raycast's.
- **SVG pictures** draw on every system the same way, from files, web and `data:` addresses. Their text is set in
  Blood Type's own fonts, a radial gradient is drawn as a straight one, and clips, masks, patterns and
  filters are left out.
- **`Toast`:** `showToast` answers at once, as Raycast's does, and not when the toast is gone.
- **Forms** run one submit action and Blood Type's built-in ones. Other actions with an `onAction` are
  left out, with a line in the plugin's log, and `onBlur` isn't called.
- **Slow data:** a render waits four seconds, then shows what it has. The rest of a list, grid or
  detail comes when it is ready, within a minute.
- **Navigation** works while an action, a submit or a `no-view` command runs. An action has ten
  seconds; its code goes on after that, but can't move the launcher.
- **A pushed screen** doesn't get the React context of the one below it.
- On Linux an extension still has to suit Linux: AppleScript, `/Applications` and macOS programs
  aren't there. An extension made only for macOS can still be built and tried.
- **`BrowserExtension`** needs a [connected browser](browser.md) and asks you for each site. `getTabs` lists the
  browser used last.
- **AI tools:** a tool's `confirmation` is asked in Blood Type's window, without its `image`. The model's input schema
  is read from the type of the tool's parameter: object types, unions of literals, arrays, and types of the
  same file. Other types are left open. `evals`, `skills`, and an MCP server in `ai.mcp` are left out.
- **Widgets** draw as Blood Type's cards: one thing to read large, or three lines, and three actions. A chart shows
  its latest value, a timer the moment it ends. A card is asked again when the launcher opens, not while it is hidden.
- **The menu bar** shows the extension's own icon, no pictures in rows, and submenus as `More › Item`.
- What an extension in Bun keeps only in memory is gone when its process ends, after five minutes without work.

In the sandbox only:

- **Nothing synchronous reaches the computer.** `readFileSync`, `existsSync`, `execSync` and the like throw.
- **`environment.assetsPath`** isn't a real path. It works in images and Markdown, not with `fs`.
- **`fetch`** has no streams and no binary bodies.
- **`toLocaleString`** follows no locale.
- **npm packages** can't use `Proxy`, `Intl`, `Symbol.for`, private `#members` or classes written as functions
  (`A.prototype.b = …`). The build looks for these and takes Bun.

## Safety

An extension is someone else's code, and translating it doesn't make it safe.

- Building reads the extension and bundles it. It doesn't run it or its packages. Building its Swift part does run its
  build scripts, which is why that waits until you agree.
- **In Bun nothing holds an extension back.** It runs as you, with all your files, and Blood Type's permissions don't
  limit it. The install asks first. Say yes only if you trust its author.
- In the sandbox the plugin reaches the computer only through services that check
  the permissions in `plugin.toml`. Read that list before you install.
- `process` lets a plugin run any program as you, which undoes the sandbox. `fs` and `child_process`
  both ask for it. Install such a plugin only if you trust its author.
- Password preferences go to the system's keychain. `LocalStorage` and `Cache` are plain JSON on disk.
- Check the extension's licence before you share a translated copy.

## Working on the translator

The tests run in Bun's engine, which takes more than Psychoscript does. Try a sandbox build in the app too.

| | |
|---|---|
| `cli.ts`, `store.ts`, `src/` | the two command lines, the store's installer, the manifest, permissions, the bundle and its checks |
| `runtime/` | what is bundled in: a small React, the Raycast API and the Node shims |
| `bun/` | the Bun way: the proxy, the line between it and the process (`link.ts`), and the process's side (`serve.ts`) |
| `fixtures/hello-raycast/` | a sample extension and, in `dist/`, the plugin built from it |
| `test/` | tests in Bun, which run built plugins under Blood Type's own `resources/runtime.js`, and start real Bun processes |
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

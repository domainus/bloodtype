# Roadmap

Blood Type is not aiming for Raycast parity. [Tinycast](https://github.com/abue-ammar/tinycast) (Swift, macOS) is the reference for how a feature behaves and stays fast. What works today is in the [README](../README.md).

## In progress

- **Linux on Wayland, for Bazzite:** hotkeys, pasting, windows and system actions on KDE Plasma, and an installer for systems with a read-only `/usr`. It runs on Bazzite, and its hotkeys work on GNOME too. [`linux.md`](linux.md) has what works where, what has been seen to work, and what is left to try.

## Next

- **More Raycast extensions:** the Raycast Store command installs most of the popular ones ([`raycast.md`](raycast.md)). Try the ones that sign in with real accounts. [`raycast-comparison.md`](raycast-comparison.md) has what Raycast still has.
- **Try the rest on a Mac:** [`mac-check.md`](mac-check.md) lists what hasn't been.
- **A Homebrew cask.**
- **Launch at Login on Linux:** the Settings switch turns the installer's systemd user service on and off, or writes an autostart entry where there is no service; try the switch itself on Bazzite.

## Later

- **`bloodtype mcp`:** the command table served over stdio, so any MCP client (Claude Code, OpenCode in other folders) can drive Blood Type.
- **More AI providers:** Anthropic's API directly, behind the same chat and transcript.
- **Window management:** Spaces, and layouts on Linux.
- **Backups:** encrypted ones.
- **Themes:** a picture behind the window.
- **`bloodtype://` links on Linux** that start Blood Type when it isn't running.
- **Quicklinks:** Raycast's `{clipboard}` and `{date}` placeholders in imported ones.
- **Actions of plugins on app rows**, such as Auto Quit's.
- **Open Camera on Linux** (it needs a V4L2 backend).
- **The rest of Linux:** the Hyper Key, text expansion, and copying without `wl-copy`, which takes the focus for a moment with Fedora 43's wl-clipboard.

## File search: a stopgap, likely replaced

File search follows [Nanolight](https://github.com/justrach/nanolight) (`src/files.zig`, MIT): no index of our own. On macOS it asks Spotlight (`mdfind -onlyin`) up to four times per query, strictest first, then ranks the names with Blood Type's own matcher.

- **Probably replaced eventually** by an index of our own, as Tinycast has (`Tinycast/Features/FileSearch/`): a helper process crawls the chosen folders into a compact mapped file, FSEvents keeps it current, and every keystroke searches in process in a few milliseconds, with a Recent list on an empty query. The `Files` service and the plugin stay; only `libs/os/files.blood` and `app/files.blood` change.
- **Linux needs something better than `plocate`:** it may not be installed, and it is only as fresh as its daily `updatedb`. The same index fits.

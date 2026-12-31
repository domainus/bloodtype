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

- **More AI providers:** Anthropic's API directly, behind the same chat and transcript.
- **Backups:** encrypted ones.
- **Themes:** a picture behind the window.
- **`bloodtype://` links on Linux** that start Blood Type when it isn't running.
- **Open Camera on Linux** (it needs a V4L2 backend).
- **The rest of Linux:** the Hyper Key, text expansion, and copying without `wl-copy`, which takes the focus for a moment with Fedora 43's wl-clipboard.

## File search

Files are found through an index of our own on both systems (`libs/recall`, `app/recall.blood`): no Spotlight, no `plocate`.

- **Changes inside a file** are seen by the next whole run, up to 15 minutes later; new, renamed and removed files within seconds of opening the launcher. FSEvents and `fanotify` would close that gap.
- **Pictures and scanned pages** are found by name and date only. The text recognition screenshots use could read them.
- **A small transformer** could put the best twenty answers in a better order, for some tens of milliseconds more.

# Changelog

## 0.6.0 · 2026-12-26

### Windows add-on

- Drop files and folders onto the executable or a shortcut, then choose a device. Support the host’s stable `current` shortcut and reject stale helper paths.
- Keep the PIN and outgoing progress panel compact. Show transfer status and incoming approval in the panel without Windows notification banners.
- Follow RustyFiles’ shared colours, language, font, text size, window material and HyperGlass settings on launch and while open. Keep the existing draft and active transfers.
- Check received HTTP and HTTPS links before offering Open. Preserve explicit approval for each incoming transfer.
- Cover Unicode and mixed selections, empty and nested folders, repeated launches, loopback and updates.

### Separate RustyFiles proposals

The [optional patches](integration/README.md) add Send to, an opt-in Control Centre button and a global shortcut configured from the add-on card. These require changes in RustyFiles. Installing this ZIP alone does not add them. Both the shortcut and the button start disabled.

## 0.5.0

- Experimental Community release with a standalone panel and helper, multilingual UI and explicit confirmation of incoming offers.

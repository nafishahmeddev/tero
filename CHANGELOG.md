# Changelog

All notable changes to Tero are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- **AI, off until you switch it on** (Settings › AI), with the model you choose: Apple's on-device model on Macs that have it, a local server, Anthropic, or any OpenAI-compatible service. Secrets are masked, and you see what goes to a cloud model before it is sent. API keys stay in the system keychain.
  - **Ask** (⌘I): a command from plain words.
  - **Explain** and **Suggest a fix** for selected output, from the terminal's menu.
  - A fix offered when a command fails, in shells that report their commands (OSC 133).
  - Nothing runs by itself: a command is typed at the prompt without Return, and Tero's own rules mark the ones that change the system or can't be undone.
  - Secrets are masked before anything is sent, and a host can be set to never send.
- A right-click menu in the terminal, with Copy, Paste and Find.

### Security

- Moving the plain hosts file from before safes into a safe no longer keeps a plain copy (`vault.json.migrated`). The file is erased once the new safe reads back the same. On start, Tero also erases plain copies left by 0.1.0, but only when a safe file exists.

## [0.1.0] - 2026-12-18

The first public version.

### Added

- **Hosts:**
  - Grid and list views, groups, tags and search.
  - Jump-host chains.
  - Import from `~/.ssh/config`.
  - An operating-system mark on each host.
- **Safes:** encrypted stores (AES-256-GCM) for hosts, keys and snippets.
  - Optional password (Argon2id) so a safe opens on another computer.
  - Several safes, chosen from the title bar.
  - Moving a host between safes.
- **First run:** a guided setup that creates the first safe with its password, brings in hosts and keys from `~/.ssh`, and picks a theme.
- **Terminal:**
  - A GPU-drawn emulator (alacritty_terminal) with 256 and true colour.
  - Mouse selection, copy and paste, scrollback and find.
  - 35 colour schemes, with a font and scheme per host.
- **Split view:**
  - Split right or down, with drag to rearrange.
  - Maximise a pane.
  - Broadcast typing to every pane of a tab.
- **Local terminal** tabs on macOS and Linux.
- **SFTP:** a two-pane browser with transfers and progress.
- **Port forwarding:** local, remote and dynamic SOCKS5 rules per host.
- **Keys:**
  - Discovery in `~/.ssh` and import of OpenSSH and PuTTY keys.
  - Passwords and passphrases saved in the system keychain.
- **Known hosts:** a trust prompt with the key's fingerprint, and a page to forget a host.
- **Snippets** and a **connection log**.
- **Settings:** Night and Day themes, terminal font, size, line height, cursor and scrollback.
- **Keyboard shortcuts** per platform, listed in Settings.
- **Packages:** macOS (`.dmg`, `.zip`), Linux (`.deb`, `.tar.gz`) and Windows (installer `.exe`, `.zip`), built by GitHub Actions.

[Unreleased]: https://github.com/nafishahmeddev/tero/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/nafishahmeddev/tero/releases/tag/v0.1.0

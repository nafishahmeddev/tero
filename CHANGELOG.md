# Changelog

All notable changes to Tero are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0] - 2026-12-21

"Stay connected": sessions that survive a dropped network or a sleeping Mac, and a terminal that tells you what happened while you looked away.

### Added

- **Reconnect by itself.** A lost connection is tried again, starting after 1 s and waiting up to 30 s between tries, for 15 minutes. Tero stops on a refused sign-in or when you press Stop. The terminal stays as it was, with a line at its foot showing the way to the server and where it broke. After a reconnect, a divider separates the old output from the new. After the computer sleeps, every connection is checked. Drops and returns go in the connection log. Turn it on or off in Settings › General or for each host.
- **Tab activity.** A tab you aren't looking at shows the most pressing thing its sessions did: waiting for you, failed, rang, done, or new output. While a command runs, it shows a ring. Looking at the tab clears it.
- **Notifications** (macOS) for a tab out of sight:
  - a long command ends;
  - a command waits for you;
  - the bell rings, or a program sends a notification.

  Clicking one brings its tab to the front. Choose which kinds in Settings › General, and turn them off for a host.
- **Progress from programs** (OSC 9;4) fills the tab's ring and runs along the top of the pane.
- **Highlighted words:** up to 32 words, in the scheme's red, yellow, green or blue, with an errors-and-warnings preset. A host can have its own list.
- **Copy from programs** (OSC 52): for each host, Ask, Allow or Never. Programs can never read your clipboard, and more than 1 MB is refused.
- **Links and paths:** hold ⌘ (Ctrl on Linux and Windows) to see where a link or path goes, and click to open it:
  - web links in your browser;
  - server paths in Files;
  - local paths in your file manager.

  The terminal's menu adds Open link and Copy link.
- **The progressive keyboard protocol**, for programs that ask for it: every key and modifier can be told apart, including repeats and releases. Tero's own shortcuts still come first.
- **Check for updates** in Settings › About. When on, Tero asks GitHub once a day. A newer version is announced once, and marks the Settings gear until you update. Nothing about you or your hosts is sent.

### Changed

- "Shells report their commands" moved to Settings › General: command marks no longer depend on AI.
- Local macOS builds are signed with a lasting identity, so the keychain stops asking again after each rebuild.

## [0.2.0] - 2026-12-19

### Added

- **AI in the terminal**, off until you switch it on in Settings › AI. This is its first version.
  - **Ask in place:** press ⌘I (Ctrl+Shift+I on Linux and Windows) or type `#` at an empty prompt. There is no side panel: answers stand between the terminal's own lines, in its colour scheme.
  - **One step at a time:** an answer suggests one command. Run makes it the real command, its output is read, and the next step follows until the problem is solved.
  - **One conversation per session:** every question, answer and command is kept in mind. See what goes with a question, take parts out, fold it to one line, or start anew.
  - **Picks up later:** the last conversation on each host is kept sealed in your safe for 7 days. It can be turned off.
  - **Explain** and **Suggest a fix** for selected output, and a fix offered when a command fails.
  - **The model you choose:** Apple's on-device model (Apple silicon, macOS 26 or later, Apple Intelligence on), a local server, Anthropic, or any OpenAI-compatible service. API keys stay in the system keychain.
  - **You decide:** no suggested command runs until you press Run. Commands that can't be undone ask first and name the host. Secrets are masked before anything is sent, you see what goes to a cloud model first, and a host can be set to never send.
- A right-click menu in the terminal, with Copy, Paste and Find.

### Changed

- First run shows a picture of what each step makes, beside the step. A locked safe uses the same layout.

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

[Unreleased]: https://github.com/nafishahmeddev/tero/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/nafishahmeddev/tero/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/nafishahmeddev/tero/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/nafishahmeddev/tero/releases/tag/v0.1.0

# Architecture

Tero is a Cargo workspace of six crates. Each one depends only on the
crates above it in this list:

| Crate | Depends on | Role |
| --- | --- | --- |
| `tero-ai` | none | What is sent to a model and what may come back. No UI code. |
| `tero-core` | `tero-ai` | The engine. No UI code. |
| `tero-term` | none | Terminal state and its iced widget. |
| `tero-ui` | none | The design system: tokens, theme, styles, components. |
| `tero-gallery` | `tero-ui` | The living style guide. |
| `tero-app` | all of the above | The `tero` binary. |

The GUI is [iced](https://iced.rs) 0.14, drawn with wgpu (with a
tiny-skia software fallback). No web view is involved.

## tero-core

| Module | What it does |
| --- | --- |
| `client`, `shell`, `local` | SSH connections (russh) with jump-host chains, PTY shells, and local shells. |
| `tunnel`, `socks5` | Port forwarding: local, remote, and dynamic SOCKS5. |
| `sftp` | Remote file operations and transfers. |
| `safe/` | Encrypted safes: `sealed.rs` is the file format, `keys.rs` stores keys, `shelf.rs` is the list of safes and every operation on it. |
| `password` | The password rule (12 characters at least) and the strength meter. |
| `keychain`, `keys` | System keychain access, and key discovery and parsing (OpenSSH and PuTTY). |
| `known_hosts` | Tero's own `known_hosts`. It also reads OpenSSH's. |
| `ssh_config` | Import from `~/.ssh/config`. |
| `home`, `settings`, `history`, `appearance`, `layout`, `model`, `os` | Tero's folder, preferences, the connection log, the terminal look, saved layouts, the data model, and OS detection. |

The safe design is in [research/safes.md](research/safes.md).

## tero-term

`model.rs` wraps `alacritty_terminal`'s grid and parser. `view.rs` is
the iced widget, and `input.rs` turns key presses into bytes. The crate
knows nothing about SSH: the app feeds it bytes and reads its output.

## tero-ui

- `tokens.rs`: every size, gap, padding and radius.
- `theme/`: the Night and Day themes, the brand colour, and the terminal schemes (`schemes.rs`).
- `style/`: style classes for each iced widget.
- `components/`: the parts screens are built from, such as `chrome` (the title bar), `modal`, `menu`, `side_pane`, `find_bar`, `onboarding` and `setup`.
- `icon.rs` and `os_mark.rs`: interface icons (Lucide) and operating-system marks (Simple Icons). Both are drawn from fonts that the `scripts/` folder builds.
- `fonts.rs`: bundled fonts, installed before iced starts.
- `headless.rs`: draws and drives widgets without a window, for tests and screenshots.

Every value and decision is explained in [design-system.md](design-system.md).

## tero-app

- `app/`: the application state.
  - `mod.rs` holds the state, `Message` and the subscriptions.
  - `update.rs` is a router only: each arm calls one handler.
  - Handlers are grouped by area: `tabs`, `safes`, `library`, `sftp`, `prompts`, `shortcuts`, `onboarding`, `log_book`, `workspaces`.
- `screen/`: drawing for each page (hosts, sessions, files, settings and others). Screens use `tero_ui` components only.
- `session.rs`, `workspace.rs`: one tab's panes and sessions, and every tab with all the drag-and-drop rules.
- `net.rs`: bridges `tero-core` connections to the UI, for host-key prompts and keyboard-interactive rounds.
- `keymap.rs`: the single table of shortcuts, per platform. Settings › Shortcuts shows it. The reasoning is in [research/terminal-shortcuts.md](research/terminal-shortcuts.md).
- `look.rs`: resolves a host's terminal look.
- `platform/`: window setup for each operating system (the macOS title bar, Caps Lock).
- `design_lint.rs`: a test that fails when an app view uses a literal size, a hand-made colour, or a text-size override.
- `shot.rs`: renders app screens to PNG for documentation, from demo data.

## Tests

- Unit tests sit next to the code they test. Every rule in the logic has one.
- `app/input_tests.rs` drives the drawn window headlessly: clicks, keys and focus changes.
- Live SSH tests are `#[ignore]`d and need a server; see [CONTRIBUTING.md](../CONTRIBUTING.md).

## Demo data

`scripts/demo-profile.sh <dir>` makes a profile with demo hosts, and the
`demo_sshd` example in `tero-core` serves a fake SSH and SFTP server.
Screenshots are only ever made from these, never from a real profile.

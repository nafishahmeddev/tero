<p align="center">
  <img src="assets/brand/tero-app-icon.svg" width="96" alt="Tero">
</p>

<h1 align="center">Tero</h1>

<p align="center">
  A fast, native SSH client for macOS, Linux and Windows, written in Rust.<br>
  Hosts, split terminals, SFTP, tunnels and keys in one small app with no web view.
</p>

<p align="center">
  <a href="https://github.com/nafishahmeddev/tero/actions/workflows/ci.yml"><img src="https://github.com/nafishahmeddev/tero/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg" alt="License: GPL-3.0-or-later"></a>
  <a href="https://github.com/nafishahmeddev/tero/releases"><img src="https://img.shields.io/github/v/release/nafishahmeddev/tero?include_prereleases&sort=semver" alt="Release"></a>
</p>

<p align="center">
  <img src="docs/screens/final/01-hosts-dark.png" width="49%" alt="Hosts, Night theme">
  <img src="docs/screens/final/01-hosts-light.png" width="49%" alt="Hosts, Day theme">
</p>

## Features

- **Hosts:** grid or list, groups, tags and search. Hosts can use jump-host chains, and you can import them from `~/.ssh/config`.
- **Safes:** hosts, keys and snippets live in encrypted safes (AES-256-GCM), such as "Personal" and "Work". You can keep a safe in a synced folder or a git repository and open it on another computer with its password.
- **Terminal:**
  - GPU-drawn (`alacritty_terminal` engine), 256 and true colour.
  - Select with the mouse (double-click a word, triple-click a line), copy and paste, scrollback and find.
  - 35 colour schemes, with a font and scheme per host.
- **Split view:**
  - Split any tab right or down, into the same host or another.
  - Drag panes to rearrange them, maximise one, or type into every pane of a tab at once.
- **SFTP:** a two-pane browser (local and remote) with upload and download progress, new folder, rename and delete.
- **Port forwarding:** local (`-L`), remote (`-R`) and dynamic SOCKS5 (`-D`) rules, per host.
- **Keys:**
  - Finds the keys in `~/.ssh` and reads OpenSSH and PuTTY keys.
  - Saved passwords and passphrases go in the system keychain: macOS Keychain, Windows Credential Manager, or Secret Service on Linux.
- **Known hosts:** Tero asks before trusting a new server, keeps its own `known_hosts`, reads OpenSSH's, and lets you forget a key.
- **Local terminal** (macOS and Linux; Windows not yet), **snippets**, a **connection log**, and **keyboard shortcuts** that follow each platform's conventions.
- **First run:** a short guided setup that creates your first safe, brings in your existing hosts and picks a look.
- **Pure Rust:** `russh` on `ring`, no OpenSSL, one binary.

<p align="center">
  <img src="docs/screens/final/06-split-themes-dark.png" width="49%" alt="Split terminals">
  <img src="docs/screens/final/07-sftp-light.png" width="49%" alt="SFTP browser">
</p>

More screens: [docs/screens/final](docs/screens/final).

## Install

Download the build for your system from [Releases](https://github.com/nafishahmeddev/tero/releases):

| System | File |
| --- | --- |
| macOS (Apple silicon) | `Tero-<version>-macos-aarch64.dmg` or `.zip` |
| macOS (Intel) | `Tero-<version>-macos-x86_64.dmg` or `.zip` |
| Linux x86_64 | `tero_<version>-1_amd64.deb`, or `tero-<version>-linux-x86_64.tar.gz` |
| Windows x86_64 | `tero-<version>-windows-x86_64-setup.exe` (installer), or `.zip` |

`SHA256SUMS` lists the checksum of every file.

**macOS:** builds that are not notarised are blocked by Gatekeeper the first time. Right-click Tero.app, choose **Open**, then confirm.

**Windows:** the installer is not code-signed yet, so SmartScreen may warn. Choose **More info › Run anyway**. It installs for your user only, with no administrator prompt, and adds Tero to the Start menu and to Apps for uninstalling.

## Build from source

You need stable Rust ([rustup](https://rustup.rs)).

```sh
git clone https://github.com/nafishahmeddev/tero.git
cd tero
cargo run -p tero --release
```

**Linux** also needs these system packages (Debian or Ubuntu names):

```sh
sudo apt install pkg-config libdbus-1-dev libxkbcommon-dev libwayland-dev
```

### Packages

| Platform | Command | Output |
| --- | --- | --- |
| macOS | `scripts/bundle-macos.sh [aarch64-apple-darwin]` | `target/bundle/Tero.app` and a zip |
| Linux | `cargo install cargo-deb && cargo build --release -p tero && cargo deb -p tero --no-build` | `target/debian/tero_*.deb` |
| Windows | `cargo build --release -p tero` | `target/release/tero.exe` (icon embedded, no console) |

Release builds are made by GitHub Actions: see [docs/releasing.md](docs/releasing.md).

## Where Tero keeps your data

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/dev.tero.tero` |
| Linux | `~/.config/tero` |
| Windows | `%APPDATA%\tero\tero\config` |

The folder holds:

- `settings.json`: preferences and the list of safes.
- `history.json`: the connection log.
- `known_hosts`
- `safes/`: one encrypted file per safe.

Each safe's key is kept in the system keychain. A safe with a password also opens on any computer. The design is in [docs/research/safes.md](docs/research/safes.md), and the security model is in [SECURITY.md](SECURITY.md).

Set `TERO_HOME=<dir>` to run with a separate profile, for example for demos. A profile keeps its keys in its own `keys.json` and never touches the keychain or `~/.ssh`.

## Status

Tero is in early development (0.1).

- **macOS:** used and tested daily.
- **Linux and Windows:** build and pass the tests in CI, but get less hands-on testing.
- **Mobile:** not supported.

What's planned next is in [docs/backlog.md](docs/backlog.md), and changes are in [CHANGELOG.md](CHANGELOG.md).

## Project layout

| Crate | What it is |
| --- | --- |
| `crates/tero-ai` | AI rules with no UI: cleaning, secret masking, danger ratings, prompts and the model providers. |
| `crates/tero-core` | The engine, with no UI: safes, settings, SSH with jump chains, local shells, tunnels, SFTP, keychain and known hosts. |
| `crates/tero-term` | Terminal emulator state and its iced widget. It knows nothing about SSH. |
| `crates/tero-ui` | The design system for iced: tokens, the Night and Day themes, styles, components and icons. |
| `crates/tero-gallery` | A living style guide that renders every token and component. |
| `crates/tero-app` | The `tero` application. |

More in [docs/architecture.md](docs/architecture.md), and the full docs index is [docs/README.md](docs/README.md).

## Contributing

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first; the design system rules there matter as much as the code. Report security issues privately, as [SECURITY.md](SECURITY.md) describes.

## Licence

Tero is free software: you can redistribute it and modify it under the terms of the [GNU General Public License](LICENSE), version 3 or (at your option) any later version. SPDX: `GPL-3.0-or-later`.

Fonts, icons and colour schemes bundled with Tero keep their own licences (SIL OFL 1.1, ISC, CC0, MIT). They are listed in [CREDITS.md](CREDITS.md).

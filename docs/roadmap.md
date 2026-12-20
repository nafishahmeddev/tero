# Tero roadmap

What each release brings, in order, and where it stands. The evidence
and the reasons for this order are in
[research/next-features.md](research/next-features.md). Smaller open
work is in [backlog.md](backlog.md).

Every release goes through the same phases in order: plan, architecture,
design, logic, audit. A phase can be reopened when later work proves it
wrong. A release is tagged only after the audit, and only when Nafish
asks.

| Mark | Meaning |
| --- | --- |
| ✓ | Done |
| ✱ | In progress |
| ○ | Not started |

## Released

| Release | Date | What it brought |
| --- | --- | --- |
| 0.1.0 | 2026-12-18 | Hosts, safes, split terminals, SFTP, tunnels, keys, local terminal, connection log. |
| 0.2.0 | 2026-12-19 | AI that works one step at a time, with the model you choose. |

## 0.3 "Stay connected" ✱

You can leave work running and come back to it, and Tero tells you
when a session needs you. Plan:
[design/stay-connected-v0.3.md](design/stay-connected-v0.3.md).

| Phase | State |
| --- | --- |
| Plan | ✓ |
| Architecture | ✓ (two checks wait for the Mac: a real sleep, and the notification prompt) |
| Design | ✱ (parts and gallery done; app screens next) |
| Logic | ○ |
| Audit | ○ |

What it brings:

1. A dropped connection reconnects by itself, keeping the scrollback.
2. Each tab shows what its session is doing: running, done, failed,
   waiting for you, rang the bell, new output.
3. A system notification when a long command ends, a program rings the
   bell, or a program sends one.
4. Progress bars that programs report, on the tab.
5. The modern keyboard protocol, so editors and agents can tell
   Shift+Enter from Enter.
6. Links and file paths open with ⌘-click (Ctrl-click on Linux and
   Windows).
7. Programs on the server can copy to the clipboard, with your
   permission.
8. Words you choose are highlighted in the output.
9. Check for updates: Tero asks GitHub once a day (or when you press
   the button) and says when a newer version is out, with a link to
   what's new. It never installs anything by itself.

## 0.4 "Sessions that survive" ○

Work keeps running on the server while you're away, and you come back to
it from any computer.

1. "Keep session on the server", per host. Each tab is a pane of a tmux
   session that Tero drives through tmux's control mode, so the
   scrollback, command marks, find and AI keep working, and output
   missed while away comes back.
2. tmux windows and panes on the server show as Tero's own tabs and
   splits.
3. When the server has no tmux 3.2 or later, Tero says so and keeps
   plain reconnecting.

Why control mode and not a plain `tmux attach`: tmux reads the shell's
command marks itself and doesn't pass them on, and an attach redraws
only one screen. A plain attach would quietly break command blocks,
tab states and AI, and lose output. In control mode Tero gets each
pane's raw output, marks included.

## 0.5 "Keys and config" ○

1. Keys in the Secure Enclave, signed with Touch ID (macOS).
2. Choose the agent per host or for the app: password managers, Secure
   Enclave agents, macOS's own provider, Pageant on Windows.
3. Post-quantum host keys and user keys (`ssh-mldsa44-ed25519`).
4. Compression removed.
5. Certificates refreshed by a command before connecting, with their
   expiry shown.
6. All of `ssh_config`: `Include`, `Host *` defaults, forwards, the whole
   `ProxyJump` chain, `ProxyCommand`, `RemoteCommand`, `SetEnv`.
7. Add hosts from a mesh VPN or a cloud account.
8. Each session shows its key exchange, cipher and host key, and notes
   when it isn't post-quantum.
9. Agent forwarding per host, off by default.

## Later ○

| Item | Waits on |
| --- | --- |
| SFTP: several files at once, resume, edit a remote file locally | Demand is lower |
| Package-manager installs | Nothing |
| Installing updates by itself | Signed releases (Nafish) |
| Signed and notarised Mac releases | A paid Apple Developer account (Nafish) |
| Local terminal on Windows | Nothing |
| Sync through a synced folder, with two computers changing it at once | Nothing |
| Screen reader support | The UI toolkit's accessibility work |

## Not planned

| Idea | Why |
| --- | --- |
| Phone and tablet apps | The UI toolkit doesn't run on phones. |
| Sharing a session by link | Needs a relay server we'd run. |
| Images in the terminal | The terminal engine can't draw them. |
| The mobile shell protocol (UDP) | Its Rust port is too young; 0.3 and 0.4 cover most of its use. |

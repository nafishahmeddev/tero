# What to build next (2026-12-21)

What people ask for in SSH clients and terminals, what Tero already has,
and what to build, in order. Evidence first, then the plan.

## How this was found

| Source | What was counted |
| --- | --- |
| Public issue trackers of six open-source terminals and SSH clients, and of one remote-editing extension | Open and closed issues, ranked by 👍 votes |
| 458 forum comments since January 2025 that mention SSH | Comments matched to themes by keyword; one comment can count for several |
| Tero's own code (0.2.0) | What each request needs, and whether Tero has it |
| Library sources in the cargo registry (russh 0.66.2, russh-sftp 4.0.0, alacritty_terminal 0.26) | Whether a feature can be built without new crates |

Votes measure what people who file issues want, not all users. Keyword
counts over-count loose matches. Both are used only to rank, not as
exact sizes.

## What people ask for

| Theme | Evidence |
| --- | --- |
| Sessions that survive a dropped connection or a sleeping laptop | Top request in a remote-editing tracker (566 votes). A request for a resumable remote terminal protocol (139) and for the mobile shell (50). 22% of forum comments. |
| Remote tmux sessions shown as the terminal's own tabs and panes | 525 votes in one terminal's tracker, 31 in another's |
| Running coding agents on a remote machine over SSH | 22% of forum comments. People leave the agent in tmux and come back from another device. They ask to be told when it waits, and to paste images. |
| Hardware-held keys (Secure Enclave, security keys, Touch ID) | 17% of forum comments. Agent issues (Windows agent, choosing an agent socket) have 10 to 20 votes each. |
| Clickable links and file paths | 221 votes |
| Keyword highlighting in output | 31 votes |
| SFTP: folders, speed, editing a remote file | Folder transfer 27 votes (shipped there), download speed 17, "edit remote file and upload on save" asked in several trackers |
| `ssh_config` fidelity (`Include`, `RemoteCommand`, nested groups) | 8 to 13 votes each |
| Automatic updates, store and package-manager installs | 14 votes for updates that work, 13 for a Linux app-store package |
| Subscriptions and cloud-only sync | The main reason given for leaving paid clients: 4% of comments |
| Phone and tablet use | 31% of forum comments, nearly all about reaching a remote agent from a phone |

## What changed in SSH and on the platforms

- **Post-quantum key exchange.** OpenSSH 10.1 warns when a connection
  doesn't use a post-quantum key exchange
  ([openssh.com/pq.html](https://www.openssh.com/pq.html)). Tero already
  negotiates `mlkem768x25519-sha256` (russh feature `kex-mlkem`), but
  never says which exchange a session used.
- **Secure Enclave keys on macOS 26.** macOS now ships a security-key
  provider (`/usr/lib/ssh-keychain.dylib`) so OpenSSH can keep keys in
  the Secure Enclave. They reach Tero only through an agent today.
- **OpenSSH 10.3** removed legacy rekeying, and older SSH
  implementations may break against it. Tero's library has its own
  rekeying, so no work is needed. Not tested against a 10.3 server.

## What Tero has and lacks (from the code)

| Area | Has | Lacks |
| --- | --- | --- |
| Dropped connections | A Reconnect button; keepalive every 30 s | Reconnecting by itself; keeping the shell alive on the server |
| Terminal | OSC 133 marks, title, find, 35 schemes | Clickable links (OSC 8 links are kept but can't be opened); OSC 52 copy from remote programs; the bell is ignored; no tab activity |
| Keys | Agent through `SSH_AUTH_SOCK` (Windows: OpenSSH's pipe); certificates; keyboard-interactive; key generation | A chosen agent socket per host or app; Pageant; Secure Enclave keys without an agent; agent forwarding |
| `ssh_config` import | `Host`, `HostName`, `User`, `Port`, `IdentityFile`, the first `ProxyJump` hop | `Include`, `Host *` defaults, forwards, `ProxyCommand`, `RemoteCommand`, `SetEnv` |
| SFTP | Folders both ways, progress; 16 reads in flight per file (library default) | Several files at once, resume, edit-and-upload, drop from the system's file manager |
| Security display | Host key trust prompt | Which key exchange, cipher and host key a session uses |
| App | Release builds for 3 systems | Update check, notarised Mac build, package-manager installs, a local terminal on Windows |

Compression: russh prefers `none`, so Tero sends nothing compressed
unless a server offers only zlib. A known upload failure under zlib in
another russh-based client doesn't reach Tero by default.

## The plan, in order

Each item: what the user can do, why now, what it needs, and its size
(S: days, M: a week or two, L: several weeks). None needs a new crate
unless it says so.

1. **Sessions that survive.** (M)
   - A dropped connection reconnects by itself with backoff, after
     sleep and network changes. Scrollback stays and the tab shows
     "Reconnecting" with a countdown and Cancel.
   - Optional per host: **Keep session on the server**. Tero starts the
     shell inside tmux or screen, when the server has one, and attaches
     to the same session on every reconnect. Work left running (a build,
     a coding agent) is there when you come back, from any computer.
   - Why: it is the top request in every source.

2. **Know when a session needs you.** (S)
   - Each tab shows new output, waiting for input, done, or failed,
     using the OSC 133 marks Tero already reads. The bell marks the tab.
   - A system notification when a long command ends, or when a program
     in a background tab asks for input. Off per host.
   - Why: people leave agents and builds running remotely and check
     back. Tero already has the marks.

3. **Remote tmux as Tero's own tabs and panes.** (L)
   - tmux's control mode is a text protocol: Tero would draw each tmux
     window as a tab and each pane as a split. Scrollback, find,
     selection and AI work as in any pane, and the layout lives on the
     server.
   - After 1, which gives the reattach. Built in-house: the protocol is
     small, and no maintained Rust library covers it.

4. **Keys held by hardware.** (M)
   - Choose the agent per host or app-wide. The known agent sockets are
     found by themselves: password managers, Secure Enclave agents and
     macOS's own provider. Pageant on Windows.
   - On a Mac: **New key › In the Secure Enclave**. Signing asks for
     Touch ID, and the key can't be copied off the Mac. Built through
     Tero's existing Swift bridge and russh's `Signer`. Its prompt and
     its use on a Mac without Touch ID still need a test.
   - Agent forwarding per host, off by default.

5. **Terminal basics.** (S each)
   - Links and file paths open with ⌘-click (OSC 8 and plain text).
   - OSC 52: a remote program (tmux, an editor) can copy to the
     clipboard. Off by default, and paste from remote is never allowed.
   - Highlight words in output (error, warning, your own list), per host.
   - Images in the terminal: not possible with the current emulator
     engine. Not planned.

6. **Import all of `ssh_config`.** (S)
   - `Include`, `Host *` defaults, `LocalForward`/`RemoteForward`/
     `DynamicForward` as tunnels, the whole `ProxyJump` chain,
     `ProxyCommand`, `RemoteCommand` and `SetEnv`. Nested groups, from
     the backlog.

7. **Say how safe each connection is.** (S)
   - The session's details show the key exchange, cipher and host key,
     and a quiet note when the server isn't post-quantum.

8. **SFTP that keeps up.** (M)
   - Several files at once and a queue, resume after a drop, drop files
     from the system's file manager.
   - Open a remote file in a local editor; saving it uploads it.

9. **Updates and installing.** (S for Tero, plus your decisions)
   - Settings checks GitHub for a new version and links to it. It never
     installs anything by itself.
   - Package-manager installs for each system.
   - A notarised Mac build needs a paid Apple Developer account: your
     decision.

10. **Local terminal on Windows** (ConPTY), already in the backlog. (M)

11. **Sync without a cloud of ours.** (S)
    - A safe can already live in a synced folder. Make that a choice in
      first run and Settings, and handle two computers changing it at
      once.

## Looking forward (2026 to 2028)

What is changing around SSH, and what each change asks of Tero. Checked
against Tero's code and its libraries' sources on 2026-12-21.

| Change | Evidence | What Tero should do | Size |
| --- | --- | --- | --- |
| Post-quantum signatures are arriving | OpenSSH 10.6 (October 2026) enables the hybrid `ssh-mldsa44-ed25519` signature, after 10.4 shipped it as experimental. Tero already negotiates a post-quantum key exchange. | Accept post-quantum host keys and make post-quantum user keys. russh 0.66 has this behind its `key-mldsa` feature, using the same name OpenSSH 10.6 uses. It adds the `ml-dsa` crate, which needs your yes. Interop with a real 10.6 server is not yet tested. | S |
| SSH compression is now a known risk | The "Crossing the Streams" paper (2026) recovers plaintext across channels that share one zlib context. OpenSSH 10.6 removed the dictionary part of deflate. | Drop the `flate2` feature. Tero always prefers no compression, so nothing is lost: it removes dead code and a risk. | S |
| Static keys give way to short-lived certificates | Identity-provider sign-in that issues a certificate valid for minutes or hours is the documented pattern from several access vendors and an open-source CA. | Tero reads certificates already. Add a per-host "Before connecting, run" command that refreshes the certificate, and show its expiry on the host. | M |
| Access runs through helper commands | Zero-trust access tunnels, cloud session managers and mesh-VPN userspace mode all connect through `ProxyCommand`. | Support `ProxyCommand` (item 6). Without it, Tero can't reach hosts behind these services at all. | M |
| Hosts come from a network or cloud, not a typed list | Mesh VPNs and cloud accounts already know every machine. | Add "Add hosts from" a mesh-VPN machine list (its local status command) and from a cloud account through its own CLI. Hosts stay in the safe, and Tero offers new ones without adding them by itself. | M |
| Programs tell the terminal how they are doing | `OSC 9` and `OSC 777` notifications and `OSC 9;4` progress are used by build tools, systemd and coding agents. Tero's parser drops them. | Show progress on the tab and raise the system notification (part of item 2). Tero's own OSC 133 reader is where these are parsed. | S |
| Modern keyboard protocol | Editors and coding agents ask for the progressive keyboard protocol (CSI u) to tell Shift+Enter from Enter. The terminal engine tracks the mode, but Tero's key encoder always sends `\r`. | Encode keys by the protocol when a program turns it on, with tests per flag. | M |
| Agents run on servers for hours | Remote-agent write-ups name dropped connections, missing notifications and stalled approval prompts as the main problems. | Items 1 and 2, plus "waiting for input" when a program prompts and stays silent. | in 1 and 2 |
| Screen readers | The UI toolkit has no accessibility tree in 0.14, so VoiceOver can't read Tero. | Follow the toolkit's accessibility work. A real gap, and outside Tero's code today. | blocked |

Not taken up:

| Idea | Why not |
| --- | --- |
| Share a live session by link | Every tool that does this needs a relay server, which goes against "no cloud of ours". Two people on one server can share a tmux session through item 3. |
| Images in the terminal | The terminal engine has no image support. |

## Proposed releases

| Release | Contents | Why together |
| --- | --- | --- |
| 0.3 "Stay connected" | Items 1, 2 and 5, notifications and progress from programs, the keyboard protocol | Each is small alone; together they let you leave work running and come back to it. Tero already has the parts they build on: OSC 133 marks, the bell event, link data in cells. |
| 0.4 "Keys and config" | Items 4, 6 and 7, post-quantum keys, no compression, certificate refresh, adding hosts from a network or cloud | All touch how a connection is set up and signed in. |
| 0.5 "Server-side workspace" | Item 3 | Needs 0.3's reattach. tmux 3.2 or later (2021) for flow control; Ubuntu Server ships tmux. |
| Later | Items 8 to 11 | Smaller demand, or wait on your decisions. |

### 0.3 in detail

- **Reconnect by itself.** After a drop: wait 1, 2, 4, 8, then 30 s
  between tries, and try at once when the Mac wakes or the network comes
  back. Stop after 10 minutes or on a refused sign-in. Secrets come from
  the safe or the keychain as for a first connection; a host that needs
  a typed password waits for you instead of retrying.
- **Keep session on the server** (host setting, off by default). Tero
  runs `tmux new-session -A -s tero-<tab>` (or `screen -xRR`) as the
  remote command when one is installed, and says so when neither is.
  The tab keeps its name across reconnects.
- **Tab states:** new output, waiting for input (a prompt mark with no
  command), running, done, failed (OSC 133 exit code), bell.
- **Notifications:** when a command that ran over 10 s ends in a tab
  you're not looking at, or a background tab rings. Per host, and
  Settings › General for all.
- **Links:** ⌘-click (Ctrl-click elsewhere) on an OSC 8 link or a plain
  URL. Underlined on hover only.
- **OSC 52 copy:** off by default; asks once per host.
- **Highlight words:** a list in the host's look, with the scheme's own
  colours.
- Tests: the backoff schedule, the stop rules, each tab state from
  recorded OSC 133 streams, URL detection, and the OSC 52 permission.

## Not recommended now

| Idea | Why not |
| --- | --- |
| Phone and tablet apps | The most-mentioned theme, but the UI toolkit doesn't run on phones: it would be a second app. Items 1 and 2 cover the reason people want one (coming back to a running agent). |
| The mobile shell protocol (UDP) | The only Rust port is two weeks old with about 200 downloads, so it would need your yes for a young crate. Item 1 covers most of its use over plain SSH. Revisit when the port matures. |
| Remote desktop, serial, database clients | Asked for, but they are other products. |
| Images in the terminal | The emulator engine doesn't support them. |

## Not checked

- No measurement of Tero's SFTP speed against another client.
- The Secure Enclave path is from Apple's documentation and the russh
  source. It has not been built or tried.
- No user of Tero was asked: counts come from other projects' users.

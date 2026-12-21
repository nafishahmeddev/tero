# Stay connected (0.3): plan

Phase 1 of the project's seven phases. This plan settles every entry,
field, rule, state, number and word, so nothing is left to decide while
building. The evidence behind it is in
[../research/next-features.md](../research/next-features.md); the
release order is in [../roadmap.md](../roadmap.md).

Scope, in order of work:

1. Reconnect by itself.
2. Tab activity.
3. System notifications.
4. Progress from programs.
5. The keyboard protocol.
6. Links and paths.
7. Copy from programs (OSC 52).
8. Highlighted words.
9. Check for updates.

Out of scope: keeping the session on the server (0.4, through tmux
control mode), resuming SFTP transfers, images, and installing updates by itself (that
needs signed releases).

## Principles (each is a rule, and each is tested)

| # | Rule | Enforced by |
| --- | --- | --- |
| P1 | A session is never lost silently. Every way a connection ends has its own state and words. | `Ending` covers every case. A test feeds each one and checks the state. |
| P2 | Tero never types for you. Reconnecting starts a new shell and sends nothing to it. | The reconnect path has no call that sends input (test). |
| P3 | Tero never asks for a secret behind your back. A host whose password isn't saved waits for you instead of retrying. | Retry rule tests. |
| P4 | A host key that changed stops reconnecting and asks, as on a first connection. | Retry rule tests. |
| P5 | A program on the server can't read your clipboard, and can write to it only with your permission. | OSC 52 rule tests; clipboard reads are always refused. |
| P6 | A link opens only on a deliberate ⌘-click or Ctrl-click, and you see where it goes before it opens. | Input tests. |
| P8 | An update check sends nothing about you or your hosts, opens only Tero's own release page, and never installs anything. | Update rule tests; the URL is built by Tero, never taken from the answer. |
| P7 | Notifications are for what's out of sight: never for the tab you're looking at while Tero is in front. | Notification rule tests. |

## 1. Reconnect by itself

### How a connection ends

A session's shell task ends in exactly one of these ways. Today the
first three all look alike (`Exit(None)`); 0.3 tells them apart.

| `Ending` | How it is known | What Tero does |
| --- | --- | --- |
| `Exited(code)` | The server sent an exit status. | Closed. No reconnect. |
| `Signal(name)` | The server sent an exit signal. | Closed. No reconnect. |
| `ChannelClosed` | The channel closed with no status, while the connection is still up. | Closed. No reconnect. |
| `Lost(reason)` | The connection ended: keepalive got no answer, a network error, or the server disconnected. Read from russh's `Handler::disconnected`. | Reconnect. |
| `ClosedByYou` | You closed the tab or chose Disconnect. | Nothing. |

### When Tero tries again

All of these must hold, or the session stays closed with a Reconnect
button as today:

- The ending is `Lost`.
- The host's **Reconnect by itself** is on (default on).
- The session had signed in at least once. A first connection that
  fails is shown as a failure, as today.
- Tries have run for less than 15 minutes.
- The last try didn't end in one of the stops below.

A try ends the retrying when it:

| Result | State | Words |
| --- | --- | --- |
| Needs a password or passphrase that isn't saved | Waiting for you | "Enter the password to reconnect." |
| Hits a changed host key | Waiting for you | The host-key question, as today |
| Sign-in refused (wrong password or key) | Stopped | "The server refused the sign-in." |
| You chose Stop | Stopped | "Reconnecting stopped." |
| 15 minutes passed | Stopped | "Couldn't reconnect for 15 minutes." |

### When the next try starts

| Situation | Wait |
| --- | --- |
| First try after the drop | 1 s |
| After a failed try | Doubles each time: 1, 2, 4, 8, 16, then 30 s, never more |
| The failure came from this computer (no network, no route, name not found) | 2 s, without growing, while that lasts |
| The computer just woke from sleep | Now |
| You chose Reconnect now | Now |

Each wait is moved at random by up to ±20%, so many tabs don't all try
at the same moment. A try itself times out after 15 s.

**Waking from sleep:** a tick every 2 s compares the wall clock with
the last tick. A gap over 10 s means the computer slept. On waking,
every live session is checked with a keepalive that needs an answer
within 5 s. If no answer comes, that session counts as `Lost` straight
away, without waiting the two minutes the keepalive rule takes
(30 s pings, a drop after four without an answer). No platform API is needed. The
architecture phase proves this on macOS, and checks that the tick runs
late rather than not at all on Linux and Windows.

### What you see

The scrollback stays. While Tero is reconnecting, the terminal stays on
screen, takes no typing, and the pane gets a foot under a hairline. The
foot leads with the way to the server drawn in one line (the connecting
screen's route, small: this computer, each jump host, the server; names
in tooltips), so it shows where the way broke, then the words, then the
actions:

| State | The way |
| --- | --- |
| Waiting before the next try | Reached up to the server; the last stretch red |
| Trying | The stretch being reached carries the travelling pulse |
| No network | Every stop quiet: this computer's side is down |
| Waiting for you, or the server refused | Reached; refused shows the last stretch red |
| Stopped after 15 minutes | The last stretch red |
| Ended | No way: the server's quiet tile alone |


| State | Bar text | Actions |
| --- | --- | --- |
| Waiting before the next try | "Connection lost. Reconnecting in 8 s" (the count goes down each second) | Reconnect now · Stop |
| Trying | "Reconnecting…" | Stop |
| Waiting for no network | "No network. Reconnecting when it's back" | Stop |
| Waiting for you (password) | "Enter the password to reconnect." with the password field inline and **Remember** | Reconnect · Stop |
| Stopped | "Couldn't reconnect for 15 minutes." or another stop reason from the table above ("api-prod-01 refused the sign-in.") | Reconnect |
| Closed (no reconnect) | "Session ended (exit code 0)", "Session ended (signal TERM)" or "Session ended", as today | Reconnect |

When it is back, a quiet divider sits between the old output and the
new: "Reconnected · 21:40" (the local clock, as in the connection log),
or "Reconnected · after 3 min 10 s" when the gap is a minute or more.
It is a block between lines, like AI's, not text written into the
terminal.

The tab's dot is **Working** while it waits or tries, **Needs you**
while waiting for you, and **Failed** when stopped.

### What reconnects with it

- The host's tunnels restart, as on a first connection.
- An SFTP browser on the host reconnects the same way and reloads both
  folders. A transfer that was running fails with "Connection lost"
  (resuming comes later).
- The shell's command marks start again with the new shell. The old
  blocks stay as they were.
- AI conversations stay. A suggested command made for the old shell
  stays offered.

### Settings

| Where | Name | Values | Default |
| --- | --- | --- | --- |
| Host editor › Session | Reconnect by itself | A switch that follows Settings until changed ("As in Settings until you change it.") | As in Settings |
| Settings › General › Sessions | Reconnect dropped connections by themselves ("Tries for 15 minutes, then stops. A host can say otherwise.") | On / Off | On |

### Connection log

The entry gets two new events: "Dropped · 21:38 · no answer to
keepalive" and "Reconnected · 21:40". A drop that never came back ends
the entry: "Dropped after 2 h 4 min".

Reasons, in the log and in the session facts:

| Cause | Words |
| --- | --- |
| Keepalive got no answer | "no answer to keepalive" |
| Network error | "network error" |
| Server disconnected, with its message | "the server disconnected: <message>" |
| Woke from sleep, no answer | "no answer after sleep" |

## 2. Tab activity

Each tab, and each pane header in a split, shows what its session is
doing. The connection dot stays as it is and the activity mark sits
beside it. Only the most important mark shows. The marks follow one
rule: **rings are what is still going on, dots are what happened.**
A running command is a ring with a quarter turning slowly (still under
reduced motion); when its program reports progress, the ring fills
clockwise from the top in the progress's tone instead.

| Activity | When it starts | When it clears | Order |
| --- | --- | --- | --- |
| Waiting for you | A running command looks like it is asking something (rule below) | You look at the tab, or output moves on | 1 |
| Failed | A command ended with a non-zero code while the tab was out of sight | You look at the tab | 2 |
| Rang | The bell rang while the tab was out of sight | You look at the tab | 3 |
| Done | A command ended with 0 while the tab was out of sight | You look at the tab | 4 |
| New output | Output arrived while the tab was out of sight | You look at the tab | 5 |
| Running | A command is running (OSC 133 C, no D yet) | It ends | 6 |

"Out of sight" means the tab isn't the one in front, or Tero isn't the
app in front. "You look at the tab" means it is in front while Tero is
in front.

A session without command marks (a plain shell, or a server that
doesn't run Tero's start script) can only show Rang and New output.
Command marks no longer depend on AI: Settings › General › Sessions
has "Shells report their commands" (on), and the host editor's
Session section has "Shell reports its commands" for a host whose
shell can't take the start script. AI still hears of commands only
where it may.

**Waiting for you:** a command is running, nothing has arrived for
3 s, the cursor sits on a line that isn't empty, and that line ends in
`?`, `:`, `]`, `)` or `>`, optionally followed by one space, or
contains "password", "passphrase" or "(y/n)" in any case. A full-screen
program (alternate screen) never counts. Each part of this rule has a
test with recorded output.

Words, for tooltips and screen readers: "Waiting for you", "Failed
(exit 2)", "Rang the bell", "Done", "New output", "Running", and with
progress "Running · 64 %", "Paused at 20 %", "Failed at 80 %".

## 3. System notifications

A notification is raised when Tero or the tab is out of sight (P7) and
one of these happens:

| What happened | Title | Body |
| --- | --- | --- |
| A command that ran 10 s or more ended with 0 | Tab name | "`make build` finished in 3 min 12 s" |
| … ended otherwise | Tab name | "`make build` failed (exit 2) after 40 s" |
| A command is waiting for you | Tab name | "`apt upgrade` is waiting for you" |
| The bell rang | Tab name | "Rang the bell" |
| A program sent one (OSC 9 or OSC 777) | The program's title, or the tab name | The program's text, cut to 200 characters |

The command shown is its first line, cut to 60 characters. Durations
use the app's existing span format.

At most one notification per tab every 10 s. Ones that come sooner are
dropped, except a command ending, which replaces a pending bell.
Clicking a notification brings Tero to the front with that tab
selected.

Permission: Tero asks the system the first time it has something to
show, then shows it if allowed. If you said no, Settings shows
"Notifications are off for Tero in System Settings" with a button,
Open System Settings.

| Where | Name | Values | Default |
| --- | --- | --- | --- |
| Settings › General › Notify me when | A long command ends ("After 10 seconds or more.") | On / Off | On |
| | A command is waiting for me | On / Off | On |
| | A program rings the bell, or sends a notification | On / Off | On |

Each row leads with the tab mark it is about (Done, Waiting for you,
Rang), so the setting shows what it means.
| Host editor › Terminal | Notifications | A switch that follows Settings until changed | As in Settings |

Platforms: macOS uses the user-notification framework through Tero's
Swift bridge. Linux uses the desktop notification service over D-Bus.
Windows uses toast notifications. The architecture phase proves macOS
first, and decides how Linux and Windows are reached without heavy new
crates.

## 4. Progress from programs

Programs report progress with OSC 9;4. Tero reads it in its own OSC
reader (the terminal engine drops it), alongside OSC 133.

| OSC 9;4 state | Meaning | Shown as |
| --- | --- | --- |
| 0 | Remove | Nothing |
| 1;n | n % done | A filled bar, n % |
| 2;n | Error | The bar in the danger tone, n % (or full when n is missing) |
| 3 | Busy, no amount | A moving bar |
| 4;n | Paused | The bar in the warning tone, n % |

Values above 100 count as 100. A tab shows it in its running ring (see
2), and the number in its tooltip; a line along a tab's foot would read
as the line of the tab in front. The pane in front shows a thin line along its top,
and the pane facts show "Progress 45 %". It clears on state 0, when the command ends, and when the
connection is lost.

OSC 9 with plain text is a notification (section 3). OSC 9 followed by
a number and `;` is a different program command and is ignored.
OSC 777;notify;title;body is a notification.

## 5. The keyboard protocol

The terminal engine keeps the mode a program asks for (push, pop,
query and set, with their stack). Tero's key encoder honours it. Today
it always sends the old sequences.

| Flag | Meaning | 0.3 |
| --- | --- | --- |
| 1 | Disambiguate escape codes | Yes |
| 2 | Report event types (press, repeat, release) | Yes |
| 4 | Report alternate keys | Yes |
| 8 | Report all keys as escape codes | Yes |
| 16 | Report associated text | Yes |

Keys the app takes (its shortcuts) still go to the app, whatever the
mode. With no flags set, every key encodes exactly as today, and the
existing input tests keep passing. Each flag gets tests that compare
the encoder's output with the protocol's published examples, for
Enter, Shift+Enter, Tab, Backspace, Escape, the arrows, the function
keys, letters with each modifier, and keypad keys.

## 6. Links and paths

| Kind | Found by | Opens |
| --- | --- | --- |
| OSC 8 link | The cell's link | Its target, if the scheme is `http`, `https` or `mailto`. `file` only in a local session. |
| Plain web address | `http://` or `https://`, up to a space or a closing bracket that has no opening one, without trailing `.,;:!?` | In the browser |
| Absolute path on the server | `/` followed by path characters, in an SSH session | In Files, at that path (the file selected, or the folder opened) |
| Relative path on the server | A word with a `/`, resolved against the shell's folder (OSC 7) | As above; only when the shell has reported its folder |
| Path on this computer | As above, in a local session | In the system's file manager |

With ⌘ held (Ctrl on Linux and Windows), a link under the pointer is
underlined and the pointer becomes a hand. A ⌘-click opens it. A plain
click selects, as today. While ⌘ is held over a link, the pane footer
shows where it goes: "Opens https://example.com/…", or "Opens
/var/log/syslog in Files". An OSC 8 link whose text differs from its
target always shows the target.

The terminal's menu gets **Open link** and **Copy link** when it opens
over a link.

## 7. Copy from programs (OSC 52)

A program on the server (an editor, tmux) can ask to put text on the
clipboard.

| Host setting | What happens |
| --- | --- |
| Ask (default) | A card over the foot of the pane: "web-1 wants to copy 2.1 KB to your clipboard.", then a glimpse of the text in the terminal's type (its first 3 lines with words, each cut at 48 characters), and under them, in the UI's type so it never reads as part of the text, "and 5 more lines", then Allow · Always allow for this host · Don't allow |
| Allow | Copied, and a toast says "Copied from web-1" |
| Never | Refused without asking |

- Requests to **read** the clipboard are always refused (P5).
- More than 1 MB is refused: "web-1 tried to copy more than 1 MB."
- While a card is open, a newer request replaces the older one.
- The card closes when the session ends.

The setting is in Host editor › Terminal, named "Copy from programs",
with "Programs here may put text on your clipboard. They can never read
it." under it: Ask / Allow / Never.

## 8. Highlighted words

A host's look gets a list of words to highlight. Each word has a tone:
red, yellow, green or blue, taken from the terminal scheme's own ANSI
colours, so it fits every scheme in Night and Day.

- Words match whole words, ignoring case. A word may include spaces
  ("connection refused").
- A preset, **Errors and warnings**, adds error, failed, fatal, panic
  and refused in red, and warn and warning in yellow.
- Highlighting recolours the text only. It never changes the
  background, and never applies inside full-screen programs.
- At most 32 words per look.

Where: the look editor (Settings › Appearance, and the host's own
look), as a new section, Highlight words. The list is drawn on the
scheme's own background, each word in its colour as it will look, with
the four colours beside it as dots (the chosen one ringed in the
scheme's text colour) and a remove. Under it: "Add a word", and "Add
errors and warnings" while the preset isn't all there.

## 9. Check for updates

### When Tero checks

| When | What happens |
| --- | --- |
| 10 s after start, if the last check was 24 h or more ago | A check, quietly |
| Every 24 h while Tero stays open | A check, quietly |
| You press Check for updates | A check now, whenever the last one was |
| Check for updates automatically is off | Only when you press the button |

A check is one request for the newest release of Tero on GitHub
(`api.github.com/repos/nafishahmeddev/tero/releases/latest`), which
leaves out drafts and pre-releases. It sends `User-Agent: Tero/<version>`
and the answer's last ETag, so an unchanged answer costs nothing against
GitHub's limit. It times out after 10 s. No cookie, no ID, nothing about
the computer or its hosts.

### What counts as newer

- The release's tag, without a leading `v`, must read as a version
  (`0.3.1`). Anything else is ignored.
- It is newer when it is greater than the running version, compared as
  versions (0.10.0 is newer than 0.9.9).
- "See what's new" opens
  `https://github.com/nafishahmeddev/tero/releases/tag/v<version>`,
  built by Tero from the checked version. A link in the answer is never
  opened.

### What you see

| State | Settings › About | Elsewhere |
| --- | --- | --- |
| Never checked | "Tero 0.3.0" · Check for updates | Nothing |
| Checking | "Checking for updates…" (the button busy) | Nothing |
| Up to date | "Tero 0.3.0 is up to date · checked 21:40" | Nothing |
| A newer one | "Tero 0.3.1 is available" · See what's new | Once per version, a toast: "Tero 0.3.1 is available" with See what's new and ×. Until you update, a small accent dot on the Settings gear. |
| Couldn't check | "Couldn't check for updates: no network" (or "GitHub didn't answer", or "GitHub asked to wait") · Try again | Nothing. A quiet check that fails says nothing anywhere. |

After the toast is closed, it doesn't come back for that version. A
newer version brings it back.

### Settings

| Where | Name | Values | Default |
| --- | --- | --- | --- |
| Settings › About | Check for updates automatically ("Asks GitHub once a day. Nothing about you or your hosts is sent.") | On / Off | On |

Kept in settings: the switch, the time of the last check, the last ETag
and the version it named, and the version whose toast was closed.

### Where the code goes

| Crate | Module | What it holds |
| --- | --- | --- |
| tero-core | `updates.rs` (new) | The rules, pure: when to check, reading the answer, comparing versions, the release page's address. The one GET, through hyper and hyper-rustls, which the workspace already builds for AI. `semver` (already in Cargo.lock) compares versions. |
| tero-app | `app/updates.rs` (new) | The timer, the check task, the toast, the dot on the gear. |
| tero-app | `screen/settings.rs` | The About section's rows. |

Tests: each "when to check" rule with given clocks, tags that do and
don't read as versions, version order (including 0.10 against 0.9),
pre-releases left out, the release page built from the version, an
unchanged answer (304), each failure's words, and the toast shown once
per version.

## Architecture (phase 2)

### What was proved

Each risky part was tried in a throwaway test on 2026-12-21, then the
test was deleted.

| # | Question | Answer |
| --- | --- | --- |
| A1 | Can a client tell how a connection ended? | Yes. A test server exited, closed the channel, disconnected, had its TCP cut, and had its path frozen. russh calls `Handler::disconnected` with the reason before the channel reader returns `None`, in the same millisecond. An exit status arrives as `ExitStatus`, then `Eof` and `Close`, with the connection still up. A bare close gives only `Close`, with the connection still up. A disconnect gives `ReceivedDisconnect` with the server's message. A cut gives an I/O error. A frozen path gives `KeepaliveTimeout` after (max + 1) × interval. |
| A1b | Can a dead path be found in seconds? | Yes. Opening a channel needs the server's answer: with a 2 s timeout it reported "no answer" on the frozen path. That is the wake check: open a channel, close it at once, and count no answer in 5 s as `Lost`. |
| A2 | Does a timer show the sleep gap? | By design: `Instant` doesn't advance while macOS sleeps, so the 2 s tick fires late and the wall clock shows the gap. **Not yet seen on a real sleep.** It is checked on the Mac in the design phase, and on Linux and Windows in the audit. |
| A3 | Notifications on macOS | `objc2-user-notifications` 0.2, from the same family and version as the `objc2-app-kit` Tero uses, is already in Cargo.lock. Tero calls it in-process, with a delegate for clicks, so the Swift bridge isn't needed. **Not yet shown on screen:** the permission prompt is yours to answer, so it is tried with you in the design phase. |
| A4 | Notifications on Linux and Windows | Linux: `zbus` is already built on Linux for the keychain, so Tero calls the desktop notification service with it, and hears clicks through its `ActionInvoked` signal. Windows: toast notifications through the `windows` crate, which is already in the tree. A toast needs the app's ID, which the installer's Start menu shortcut sets. No heavy new crate either way. |
| A5 | Key release and repeat for the keyboard protocol | iced 0.14 gives `KeyPressed { repeat }`, `KeyReleased`, the physical key, and the key with and without Shift. That is all five flags need; the base-layout key is optional in the protocol and left out. |
| A6 | Drawing links and highlights without copying the grid | The terminal view already picks each cell's colour and underline as it draws. Links and highlights become spans found on the visible rows only, kept until the grid changes, and read in that same loop. |

### Where the code goes

| Crate | Module | What it holds |
| --- | --- | --- |
| tero-core | `shell.rs` | `ShellEvent::Ended(Ending)` replaces `Exit(Option<u32>)`. |
| | `client.rs` | The handler keeps the disconnect reason for the shell task. `Connection::probe(timeout)` is the wake check. |
| | `reconnect.rs` (new) | The retry rules and wait schedule, pure: time and randomness are passed in, so tests are exact. |
| | `model.rs`, `settings.rs` | Host: `reconnect`, `notify`, `clipboard`. Settings: the reconnect and notification defaults. |
| | `history.rs` | The log's `Dropped` and `Reconnected` events. |
| tero-term | `osc.rs` (new, out of `marks.rs`) | Tero's own OSC reader: 133 and 7 as today, plus 9, 9;4 and 777. |
| | `activity.rs` (new) | The tab activity rules, pure. |
| | `input/` (from `input.rs`) | `legacy.rs` for today's encoding, and `progressive.rs` for the keyboard protocol. |
| | `links.rs`, `highlight.rs` (new) | Finding spans on a row, pure. |
| | `model.rs` | `Output` gains `Notify`, `Progress`, `Clipboard`. |
| tero-ui | components | Activity mark, progress line, session bar (the bar under a terminal), permission bar. Each gets a gallery demo first. |
| tero-app | `app/reconnect.rs` (new) | Retries, the sleep tick, and the wake check. |
| | `notify/` (new) | One `Notifier` with `macos.rs`, `linux.rs` and `windows.rs`. The rules for when to notify sit in `notify/rules.rs`, pure. |
| | `session.rs` | `Status::Reconnecting(Retry)`, activity, progress, the OSC 52 request. |
| | `screen/sessions.rs` | The session bar, the divider, links on hover. |

## Tests

Every rule above gets a unit test, run with the workspace tests:

- The ending of each kind of disconnect, and which ones reconnect.
- The wait schedule, the jitter bounds, the 15-minute limit, and each
  stop.
- The sleep gap rule.
- Each tab activity: when it starts, its order, and when it clears.
- The "waiting for you" rule, on recorded output.
- Each notification rule: out of sight, at least 10 s, at most one per
  10 s, and its words.
- OSC 9;4 parsing of every state, and OSC 9 and OSC 777 text.
- Each keyboard-protocol flag against the published examples.
- Link finding: web addresses with brackets and punctuation, paths,
  relative paths with and without OSC 7, and the scheme allow-list.
- OSC 52: each setting, the 1 MB limit, refused reads, and the bar's
  replacing and closing.
- Highlighting: whole words, case, spaces in words, the 32-word limit,
  and no highlighting on the alternate screen.

## Not verified by this plan

- How each platform's notification centre groups Tero's notifications.
- The keyboard protocol with real editors and agents. That is checked
  on the Mac in the audit.

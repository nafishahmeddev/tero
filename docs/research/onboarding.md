# Onboarding: research and plan

The brief: design first run, and ask for the safe's password during it.
General UX and security sources only; no other product's screens were
looked at or copied.

## What the sources say

| Topic | Finding | Source |
|---|---|---|
| Password length | NIST SP 800-63B rev. 4: passwords that are the only factor should be at least 15 characters; 8 when another factor is used. Length matters, composition rules ("one symbol, one digit") are out. | pages.nist.gov/800-63-4/sp800-63b/passwords |
| Blocklist | Check the whole password against a list of common or breached ones. | same |
| Paste and show | Allow paste (password managers) and offer a show/hide toggle; seeing the password encourages long ones. | same; switch.ch eduID summary |
| Strength meter | Guidance while choosing is required; a meter is the usual form, based on length and the blocklist, not on character classes. | same; Netwrix, JumpCloud summaries |
| Step count | Median of 4 steps where a total is shown; 57% of flows show progress; few show an explicit skip. | saasframe.io 2026 study of 120 products |
| Skipping | Many people prefer to explore; optional steps must be skippable, mandatory ones say why they are needed. | Toptal, Smashing Magazine onboarding guides |

What this means for Tero:

- The safe file can be copied (a synced folder, git), so its password
  faces offline guessing. Argon2 slows that down, but length is what
  counts. Tero asks for **at least 12 characters** and calls 15 or more
  "strong": a short passphrase of three or four words reaches it easily.
  12, not 15, because the keychain usually opens the safe on this Mac and
  the password is typed rarely; the meter pushes towards 15.
- No composition rules. A short blocklist (the most common passwords and
  patterns: repeats, keyboard rows, counting up) marks a password weak
  whatever its length.
- Paste is allowed; the eye button shows and hides the password; a
  Caps Lock note shows while Caps Lock is on and a password field has
  focus.
- Tero cannot recover a forgotten password. It is said once, plainly,
  and confirmed with one check box: a one-time, irreversible consequence
  is the case where asking for an acknowledgement is worth the click.

## The flow

Shown at first launch: no safe exists and there is nothing from an
older version to move into one. Everyone else opens straight into the
app (a locked safe shows its Unlock page, as now).

| # | Step | In the step track | Skippable | Main button |
|---|---|---|---|---|
| 0 | Welcome | no | no | Get started |
| 1 | Create your safe | 1 Safe | no (Tero needs a safe) | Create safe |
| 2 | Bring your hosts | 2 Hosts | yes | Add N items / Continue |
| 3 | Make it yours | 3 Look | yes (defaults) | Continue |
| 4 | Ready | no | no | Open Tero |

Three numbered steps, matching the "about four" finding; Welcome and
Ready frame them and are not counted.

### Layout (every step)

- The window keeps its title band (traffic lights, drag area) with no
  tabs and no gear: nothing to reach yet.
- One centred card on the app background, `layout::SETUP_WIDTH` wide,
  `Class::Modal` surface (the overlay rule: a short focused flow is a
  centred card, never a side pane). It scrolls inside the window when
  the window is short (`centered_scroll`), so it works at the minimum
  window size (720 × 520).
- Card order: step track (steps 1–3), title, one-line lead, body, then
  the button row: Back at the left (ghost), Skip and the main button at
  the right, the main one last.
- Keyboard: Tab moves through the controls, Return presses the main
  button when it is enabled, Esc does nothing (no step is dismissable;
  Back is explicit).
- Back goes back only until something is saved: Create your safe has
  Back (to Welcome); once the safe exists, Hosts, Look and Ready go
  forward only. A made safe is renamed or given another password in
  Settings › Safes, not by walking back.

### 0 · Welcome

- Logo, "Welcome to Tero", lead "Your servers, keys and snippets in one
  place, encrypted on this Mac."
- Three rows, icon and one line each:
  - Host: "Connect over SSH, split panes, work in tabs."
  - Safe: "Everything is kept in a safe: an encrypted file you own."
  - Files: "Move files with SFTP and forward ports."
- Button: Get started.

### 1 · Create your safe

Fields:

| Field | Default | Rule | Message |
|---|---|---|---|
| Name | "Personal" | not blank, at most 40 characters | "Give the safe a name" |
| Password | empty | ≥ 12 characters, not on the blocklist | meter, see below |
| Password again | empty | equal to Password | "The two don't match" (only once something is typed) |
| Remember on this Mac | on | — | help: "This Mac's keychain opens the safe, so you type the password only elsewhere." |
| I understand… | off | must be on | "Tero can't recover a forgotten password. Keep it somewhere safe." |

Meter (four segments, from `tero_core::password::strength`):

| Level | When | Segments | Tone | Words |
|---|---|---|---|---|
| Empty | nothing typed | 0 | — | "12 characters at least" |
| Too short | < 12 | 1 | Danger | "Too short: N more characters" |
| Weak | on the blocklist, or repeats or runs | 1 | Danger | "Too easy to guess" |
| Fair | 12–14 | 2 | Warning | "Fair: longer is stronger" |
| Good | 15–19 | 3 | Success | "Good" |
| Strong | 20 or more | 4 | Success | "Strong" |

Only Empty, Too short and Weak keep Create safe disabled. The button
reads "Creating…" with a spinner while Argon2 seals the safe; the fields
are read-only meanwhile. The password is never logged, never kept after
the safe is made, and lives only in the form's state until then.

### 2 · Bring your hosts

- Reads `~/.ssh/config` (hosts) and `~/.ssh/*` key pairs (a private key
  with its `.pub`), the same folder rule as now (`TERO_HOME` profiles
  read their own `ssh/`).
- Two lists on list cards, each row a check box, a glyph, the name and
  a quiet line (`user@address:port`, or the key type and file name).
  Everything found is checked. A header line per list: "Hosts · 4 of 5"
  with a Select all / Select none link.
- Nothing found: one line, "Nothing in ~/.ssh yet. Add hosts any time
  from Hosts › New host.", and only Continue.
- Buttons: Skip, "Add 4 hosts and 2 keys" (disabled at 0).
  Adding copies into the safe; the files in `~/.ssh` stay as they are.

### 3 · Make it yours

- Theme: System / Light / Dark (segmented). Applies at once, to this
  card too.
- Terminal colours: six swatches (the default first) in a 3-column grid;
  "More in Settings" as the help line.
- Text size: the stepper, 10–20 pt.
- A small terminal preview in the chosen colours and size.
- Button: Continue (the defaults are fine, so no Skip).

### 4 · Ready

- Success glyph, "Tero is ready", lead "A few keys to get around."
- Four shortcuts from the keymap (never typed by hand here): New tab,
  Local terminal, Split right, Settings.
- Button: Open Tero (lands on Hosts).

## Rules to test (logic phase)

- Flow: the order of steps, Back from each, Skip only on Hosts,
  Continue disabled per step's rule, Esc ignored, first launch only.
- Password: length, blocklist, repeats and runs, the levels above,
  match, ack; nothing logged.
- Keychain: Remember on stores the key in the keychain; off leaves the
  safe locked at the next launch.
- Import: counts, select all/none, what is added (and that nothing in
  `~/.ssh` changes).

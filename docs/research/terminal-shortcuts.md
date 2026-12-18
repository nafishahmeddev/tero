# Terminal shortcuts

How Tero decides which keys it handles and which go to the shell, on each
platform, and why. The keys themselves live in one table,
`crates/tero-app/src/keymap.rs`. Settings › Shortcuts lists that table,
and the tests check it.

This page records the conventions as they are commonly understood
(platform guidelines, terminal standards, shell line editing). Tero's
own choices follow from them.

## The routing rule

1. **A field being typed in keeps its own keys**: copy, paste, select all
   and moving the cursor.
2. **A terminal holding the keyboard sends every key to the shell, except
   the keys in the keymap.** Those go to Tero.
3. **Anywhere else only window keys work.** Terminal keys such as Clear
   do nothing there, so nothing happens to a terminal you cannot see.

"Find" depends on where the keyboard is: in a terminal it opens the find
bar, and on the Hosts page it goes to the search field.

## Why the modifiers differ

- **macOS.** ⌘ never reaches a shell: a terminal receives no code for it.
  Every Tero key can use ⌘ without taking anything from the shell.
  Control and Option stay with the shell.
- **Windows and Linux.** Ctrl+letter is the shell's own language: Ctrl+C
  interrupt, Ctrl+D end of input, Ctrl+Z suspend, Ctrl+K kill line,
  Ctrl+W rubout word, Ctrl+U kill to start, Ctrl+L clear, Ctrl+R history
  search, Ctrl+A/Ctrl+E start/end of line. Tero uses **Ctrl+Shift** for
  its keys, which shells do not tell apart from Ctrl.
  - The exceptions are keys with no control code, which no shell can
    receive: Ctrl+= and Ctrl+0 for text size, Ctrl+, for Settings, and
    Ctrl+Tab / Ctrl+PgUp / Ctrl+PgDn for tabs.
  - Ctrl+- is taken for "smaller text" as is usual. Readline's undo stays
    reachable as Ctrl+_ (Ctrl+Shift+-), which goes to the shell.

## Keymap

| What | macOS | Windows / Linux | Where |
| --- | --- | --- | --- |
| New tab | ⌘T | Ctrl+Shift+T | window |
| Local terminal | ⌘L | Ctrl+Shift+L | window |
| Close pane | ⌘W | Ctrl+Shift+W | window |
| Next tab | ⇧⌘] or ⌃Tab | Ctrl+Tab or Ctrl+PgDn | window |
| Previous tab | ⇧⌘[ or ⌃⇧Tab | Ctrl+Shift+Tab or Ctrl+PgUp | window |
| Show tab 1–9 | ⌘1–9 | Alt+1–9 | window |
| Split right / down | ⌘D / ⇧⌘D | Ctrl+Shift+D / Ctrl+Shift+Alt+D | window |
| Next / previous pane | ⌘] / ⌘[ | Ctrl+Shift+] / [ | window |
| Pane on a side | ⌥⌘ arrows | Ctrl+Shift+Alt arrows | window |
| Focus on one pane | ⇧⌘M or ⇧⌘↩ | Ctrl+Shift+Alt+M or Ctrl+Shift+↩ | window |
| Save tab as workspace | ⌘S | Ctrl+Shift+S | window |
| Side panel | ⌘. | Ctrl+Shift+. | window |
| Broadcast to all panes | ⌘B | Ctrl+Shift+B | window |
| Settings | ⌘, | Ctrl+, | window |
| Find | ⌘F | Ctrl+Shift+F | window (in a terminal: its output) |
| Find next / previous | ⌘G / ⇧⌘G (or ↩ in the bar) | Ctrl+Shift+G / H (or ↩) | while the find bar is open |
| Minimise window | ⌘M | the system's own key | window |
| Full screen | ⌃⌘F | F11 | window |
| Hide Tero / quit | ⌘H, ⌥⌘H / ⌘Q (app menu) | the system's own keys | system |
| Scroll a page up / down | ⇧PgUp / ⇧PgDn (fn⇧↑ / fn⇧↓) | Shift+PgUp / PgDn | terminal |
| Scroll to top / bottom | ⌘Home / ⌘End (fn⌘← / fn⌘→) | Ctrl+Shift+Home / End | terminal |
| Copy | ⌘C | Ctrl+Shift+C or Ctrl+Insert | terminal |
| Paste | ⌘V | Ctrl+Shift+V or Shift+Insert | terminal |
| Select all | ⌘A | Ctrl+Shift+A | terminal |
| Clear scrollback | ⌘K | Ctrl+Shift+K | terminal |
| Larger / smaller text | ⌘+ / ⌘− | Ctrl+= / Ctrl+− | terminal |
| Text size as set | ⌘0 | Ctrl+0 | terminal |
| Start / end of line | ⌘← / ⌘→ (sends ^A / ^E) | Home / End (as typed) | terminal |
| Word back / on | ⌥← / ⌥→ (sends Esc b / Esc f) | Ctrl+← / → (as typed) | terminal |
| Delete to start of line | ⌘⌫ (sends ^U) | Ctrl+U (as typed) | terminal |
| Close find, menu, pane | Esc | Esc | wherever it is open |

Alt+1–9 on Windows and Linux matches the usual way to switch tabs there.
In a shell, Alt+digit starts a numeric argument, which is rarely typed.

## Clearing

Clear scrollback works on Tero's side and sends nothing to the shell:

- The lines above the cursor's line, and all the scrollback, are dropped.
- The cursor's line moves to the top. The prompt stays, with anything
  typed on it, and the next output lands where it would have.
- A full-screen program (an editor, a pager) owns its screen, so only the
  scrollback goes and its screen stays.

Sending a form feed (^L) to the shell instead would have the shell clear
the screen. The terminal would then keep the cleared screen in its
scrollback, which is what Clear is meant to remove.

## Option and Alt

- **macOS: Option types characters.** On many layouts Option is how
  @, €, [, ] and { are typed, so it cannot be Meta by default. Word
  movement still works because ⌥← / ⌥→ are bound to Esc b / Esc f, the
  shell's own word keys, and ⌥⌫ deletes a word (Esc DEL).
- **Windows and Linux: Alt is Meta** (Esc before the key), as shells there
  expect.
- A setting to make macOS Option act as Meta is in the backlog.

Plain PgUp/PgDn, Home/End and F1–F10 always go to the program: pagers,
editors, file managers and monitors use them. F11 is taken only off
macOS, where it is the usual full-screen key.

## Conflicts checked

| Program | Its keys | Safe because |
| --- | --- | --- |
| Shell line editing | Ctrl+letters, Esc+letters | Tero takes no Ctrl+letter, and on macOS no Option+letter |
| Full-screen editors | Ctrl+letters, Esc, Alt+letters | Esc reaches the terminal first (it only closes Tero's layers when no terminal has the keyboard) |
| Terminal multiplexers | a Ctrl prefix (b or a) | untouched |
| Pagers | letters, arrows | untouched |

## Later

- **Rebinding.** The table is data (`Binding { action, name, scope, mac,
  other }`), so user bindings can be read from settings and placed in
  front of it. Settings would then edit them.
- **Copy with plain Ctrl+C when text is selected** (Windows only), as a
  setting.

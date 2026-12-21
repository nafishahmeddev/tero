# Tero design system (v2)

Tero's own look. Every value below is reasoned from Tero's brand, from
legibility (WCAG contrast) and from a 4 px grid, never measured from
another product (the clean-room rule in CLAUDE.md). Screens use only
components, style classes and tokens from `tero_ui`: no literal sizes or
colours.

## Principles

1. **Ink and Sapphire.** One cool ink hue (OKLCH h 272) carries every
   surface in both modes; Sapphire is the only colour that says "act
   here" or "this one".
2. **Quiet chrome, loud content.** Hosts, terminals and files are what
   the user came for; frames, bands and controls step back.
3. **A 4 px grid.** Sizes, gaps and paddings are multiples of 4; 2 is
   used only inside a component (a hairline gap, a badge's inset).
4. **Soft, not round.** Corners are rounded enough to feel friendly and
   stay concentric when nested.
5. **Product-true, never generic.** Every screen passes the checklist in
   "No generic look" below before it ships.

## No generic look (a standing rule for every screen)

A screen must look made for Tero, not like a template. Check each item
on the rendered screen, in Night and Day, before it ships. If one fails,
fix the design; do not ship it as a known gap.

| Never | Instead |
| --- | --- |
| Gradients, glows, blurs, shadows used as decoration | Flat surfaces from the theme; depth from surface steps and hairlines |
| Sparkle or magic-wand icons, emoji (the sparkle marks AI, nothing else) | Lucide icons that name what the control does |
| A second accent or purple-ish tints | Sapphire alone says "act here"; tones only for status |
| Blobs, floating shapes, outlines that mean nothing | Only shapes that are Tero's own parts |
| Stock-style illustration | Pictures drawn from Tero's real UI: session cards with a real prompt, host rows, the lock, at true type and proportion |
| Everything rounded or a pill | The radius scale in Shape; pills only for counts and progress |
| Pill badges sprinkled for emphasis | A badge only for a state the person needs to know |
| Everything centred | Text and forms aligned left on a column; centring only for a lone tile or empty state |
| Filler copy: "unlock the power of", "seamless", "supercharge", "effortless" | Short, plain, specific words that say what happens |
| Made-up numbers or metrics | Only numbers that are true for the person's data |
| Mixed icon weights or sizes | One stroke weight per slot size (Icons) |
| Blurry or half-pixel lines | One-pixel hairlines on the pixel grid |

## Colour

`theme::palette::Colors` holds the roles: `bg` (window), `sunken`
(terminal, code), `surface_1`…`surface_4` (elevation, then hover and
pressed), `border_subtle`/`border`/`border_strong`, text in four
strengths, and the tones (accent, success, warning, danger, info), each
with `solid`, `soft` and `on_solid`.

### Ink ramp

Both modes come from the same hue, OKLCH h 272, at low chroma, so Night
and Day read as one family.

| Role | Night | Day |
|---|---|---|
| `bg` (window) | `#0A0F23` | `#EFF1F8` |
| `surface_1` (sidebar, panes) | `#101529` | `#F6F7FB` |
| `surface_2` (cards, fields) | `#1B2036` | `#FEFEFF` |
| `surface_3` (hover, selected) | `#232842` | `#E4E7F1` |
| `surface_4` (pressed) | `#2C3250` | `#DADEEA` |
| `text` | `#ECEEF6` | `#14182A` |
| `text_secondary` | `#9FA2B1` | `#4C5265` |
| `text_muted` | `#868BA2` | `#606578` |

Contrast ratios (WCAG 2.x):

| Text | on `bg` | on `surface_1` | on `surface_2` |
|---|---|---|---|
| Night text | 16.4 | 15.6 | 13.9 |
| Night secondary | 7.5 | 7.1 | 6.3 |
| Night muted | 5.6 | 5.4 | 4.8 |
| Day text | 15.6 | 16.4 | 17.5 |
| Day secondary | 6.9 | 7.3 | 7.7 |
| Day muted | 5.1 | 5.4 | 5.7 |

Every text strength meets AA (4.5:1) on the window, the sidebar and
cards. Disabled text is meant to be faint and is exempt. Readability on
every tinted session is tested in `theme::tint`.

### Sapphire

The brand ramp (`theme::brand::SAPPHIRE`, 50 to 900 in OKLab lightness
steps). The accent is step 400 on Night and 600 on Day; text on it is
whichever of white or ink reads better (tested: at least 4.5:1). Hover
moves one step lighter on Night and deeper on Day; pressed goes one
further. Tiles for things with no brand of their own (an unknown host, a
group) are Sapphire 800 with a white glyph, over 9:1.

### Session tint

A session wears its terminal scheme: `theme::tint` moves the surfaces
toward the scheme's pole in even 2.5 % steps (panel, resting tab,
selected row, pressed control), the top step still reading as a layer
of the terminal. The scheme's cursor is the accent when it is a clear
colour; otherwise Sapphire.

## Type

One face for the interface, Figtree (OFL), cut by
`scripts/subset-fonts.py`. macOS thickens small text as CoreText
rasterises it and iced's rasteriser does not, so each weight is cut 100
above its name (Regular at 500 … Bold at 800).

The scale is macOS's 13 pt body stepping by about 1.15:

| Role (`typography::`) | Size | Weight | Used for |
|---|---|---|---|
| `display` | 26 | Bold | empty-state hero |
| `title` | 20 | SemiBold | page titles |
| empty-state title (`text::TITLE_SM`) | 17 | SemiBold | empty states |
| `heading` | 15 | SemiBold | section, card and pane titles |
| `body` | 13 | Regular | values, names, preference names |
| `label` | 13 | Medium | buttons, list-row titles |
| `small` | 12 | Regular | subtitles, hints |
| `caption` | 11 | Regular | captions, badges |

Terminal text is JetBrains Mono (or the user's font) at 13.

Keyboard symbols (⌘ ⌥ ⇧ ⌃ ⌫ ↩ ⏎ ⎋ ⇥) are part of the UI face: each
Figtree cut carries them, baseline to cap height, so a keycap's ⌘
stands as tall and as heavy as its letter. No fallback face draws text
the UI shows (test `every_keycap_is_drawn_by_the_ui_font`).

## Icons

**One set: Lucide line icons (ISC).** OS logos are a separate font
(`Tero OS`, from Simple Icons, CC0).

- **No arrows.** An icon says what a thing is, never which way it goes:
  no arrows, pointing chevrons or turning arrows (reload, undo). The
  menu caret (`chevron-down`, on split buttons and the tab list) is the
  one pointer. Reload is said in words; a disclosure row shows + / −.
  `icon.rs`'s test `no_icon_is_an_arrow` and the font build both refuse
  an arrow.
- **Stroked for each size.** `scripts/build-icon-font.py` strokes the
  Lucide SVGs (`crates/tero-ui/assets/icons/lucide/`) into
  `TeroIcons.ttf` once per slot size, 12, 14, 16, 18, 20 and 28 px, with
  1.5 px lines (1.75 at 28), round ends and joins. So a line is never a
  blurred hairline at 14 and never heavy at 20. `Icon::view` picks the
  outline made for the slot.
- **Slots** (`tokens::icon`), a step below a filled set because an
  outline reaches the grid's edge: 12 in a chip or a path, 14 inline
  and on small controls, 16 beside a label, in the sidebar, on toolbar
  and title-bar buttons, 18 for the side panel's tabs and toasts, and in
  a 32 tile, 20 in a 40 card tile, 28 in the 56 empty-state tile. OS
  marks are filled and sit a step larger in the same tiles
  (`size::MARK_*`).
- **Optical sizes.** Drawings that fill the grid with a box (server,
  window, grid, split) are drawn 0.9 of their size so they weigh the
  same as open shapes; the table is `icon::OPTICAL`.
- Names are meanings (`Icon::Tunnel`), not drawings; `icon.rs` maps
  each to its Lucide name.

| Meaning | Lucide | Why |
|---|---|---|
| Hosts, a host with no known OS | `server` | the thing you sign in to |
| Groups | `layers` | hosts stacked into a set |
| Port Forwarding | `cable` | a wire from one port to another |
| A remote forward | `ethernet-port` | a port opened on the server |
| Jump host | `route` | the way through |
| Connect, reconnect | `plug` | plugging in; Disconnect is `unplug` |
| Known Hosts | `shield-check` | hosts you have checked |
| Keychain | `key-round` | |
| Logs | `scroll-text` | a record you read back |
| Safes | `lock-keyhole` | locked, opened with a key |
| SFTP | `folder-open` | files you are browsing |
| Upload, download | `send`, `inbox` | sent away, received |
| Import | `package-open` | things brought in from elsewhere |
| Move to new tab | `panel-top` | a window with its own tab |
| Up one folder | `folder-tree` | the folder's place in the tree |
| Sort | `list-filter` | the list put in order |
| Close a pane, leave Settings | `x` | |
| Use the default | `eraser` | the setting rubbed out |

## Shape

`tokens::radius`: XS 4, SM 6, MD 10 (controls, menu rows, tiles), LG 14
(cards, menus, pane sections), XL 20 (panels, sheets), FULL (pills,
dots). Nested corners are concentric: inner radius = outer radius less
the gap between them.

Cards have a hairline edge in both modes (`border_subtle`), firmer under
the pointer, and a 2 px Sapphire ring when selected. No drop shadows on
cards; menus and toasts float with a soft shadow.

## Space and size

`tokens::space`: 2, 4, 8, 12, 16, 24, 32, 48. Gaps between cards 12,
between toolbar actions 16, between sections 24. Paddings are named in
`tokens::inset` (screens 24 × 32, cards 12, panes 12 × 16).

One control height, 32, for buttons, fields, selects, steppers and
segmented controls, so a field and its action always line up. Sidebar
rows are 32 with 4 between them; menu rows 28.

| Thing | Size |
|---|---|
| Title bar | 52 (AppKit's unified title bar) |
| Tab on it | 32 high, 160–224 wide, squeezing to 112 |
| Sidebar | 192 wide |
| Card | 320 wide, a 40 tile |
| Toolbar band | 48 (a control with 8 above and below) |
| Pane head (split) | 32 |
| Theme row | 52, a 64 × 40 thumbnail (16:10, a terminal's shape) |
| Empty-state tile | 56 |

## Controls

Toggles follow the macOS switch: a white knob on a grey track, the
accent when on, no outline. The action inside a field (Connect in the
search bar) is the accent's soft tint. Keycaps list shortcuts in
Settings; `kbd` is the compact form inside menus.

Find bar (`FindBar`): a field above a terminal's output, then Older and
Newer (disabled until there is a query), then ×. "No match" in the
danger tone appears beside the field when nothing is found. Return goes to
the next older match, and Esc closes the bar.

Keyboard focus: every enabled button, nav row, switch, stepper step,
segment and dropdown is a Tab stop (`reachable`, in
`components/reach.rs`); disabled ones are skipped. The control with the
keyboard wears a ring in the accent, `focus::RING` (2 px) wide and
`focus::OFFSET` (2 px) outside it, following its corners, so it reads on
an accent fill too. Return or Space presses it. A pointer press anywhere
takes the ring away, so the ring only shows for keyboard use.

## Title bar

The band holds, left to right: the window's buttons, the safe and SFTP
tabs as one segmented control, the session tabs, then the gear. The safe
tab is also the safe chooser: a lock, the safe's
name and a ⌄ caret (`ChromeTab::menu`, `ChromeCaret` style, a 20 square
filled under the pointer and while open). The label goes to the safe's
pages; the caret opens the list of safes under itself from any screen.
The sidebar holds pages only and starts with Hosts.

## Panes and panels

The editing pane (`SidePane`) sits one layer up from the window
(`surface_1`) with a hairline where it meets the page; its sections are
cards (`surface_2`, hairline edge). The session side panel's tabs show
the current one raised (a card-coloured square, the glyph in the
accent).

## Lists

Every list row (`ListRow`, `FileRow`, theme rows, library rows) is one
height, `tokens::list::ROW_HEIGHT` (a small tile with 8 above and
below), and starts with a lead column `tokens::list::LEAD` wide: a tile,
or a bare icon centred in it. So titles line up down every list and
across lists on one page. Section headings and list edges share the
page's left edge. The headless layout check (`Report::misaligned`) marks
rows, leads, titles and cards with ids and fails when heights, lead or
title x, card widths or gutters differ; screenshot runs print any
`misaligned` line, and the gallery test `lists_line_up_on_every_page`
keeps the gallery at zero.

## Forms

One rhythm for every form (`components::form`, gaps in `tokens::form`):
fields 12 apart, a label 6 above its field, dense label-and-control rows
8 apart, buttons at the right 8 apart with the main one last, cards
padded 16. No two controls ever touch: the layout check reports any two
closer than `tokens::form::MIN_GAP`. The stepper is one track
(`− value +`) like a segmented control.

## Overlays: which container

Where a task opens decides whether the page behind it still makes sense,
so the container follows the task, never convenience:

| Task | Container | Why |
|---|---|---|
| Make or edit one item of the page's own list (a host, key, snippet, forward, group) | Side pane (`SidePane`) | The list stays in view; the item being edited sits beside its row |
| App-level or cross-page work (safes: new, rename, password, open file; Settings) | Centred modal (`dialog`, `large_dialog`) | It is not about the page behind, so the page should not look involved |
| Short focused flows and confirmations (delete, remove a safe, a server's new key, a password or code a server asks for, new folder, rename a file) | Centred modal, small | One decision, then back |
| Quick picks (New, sort, move to group, switch safe, tab list) | Menu or popover by its control | Nothing to type; it closes on the pick |

A modal is one component (`components::modal`): a title with a close
button, a body, buttons at the right with the main one last; three
widths, `ModalSize::Sm` 380, `Md` 440, `Lg` 540 (`tokens::layout`),
padded `space::XL`. Everything under it takes no input and no focus
(Tab and ⇧Tab stay inside), Esc, the × or a click on the scrim closes
it. The window's layers (`components::layers`) keep the page at one
place in the tree whatever opens over it, so nothing on the page loses
its state when a modal, menu or drag ghost comes and goes.

## Menus

A menu opens where it was asked for: under the control pressed (its
left edge, 4 below) or at the pointer for a right click. Only the
control knows where it is, so a view never makes up a point for a menu
(the design lint fails on one). `components::anchor` keeps it at full
size inside the window, 8 from the edges, and never higher than the foot
of the title band's controls (`tokens::layout::MENU_TOP`), so it never
covers the window's own buttons or the tabs; it moves left and up to fit
rather than shrinking. The test
`every_menu_opens_beside_what_opened_it` clicks and right-clicks across
every safe page, empty and filled, and checks each menu that opens.

## Counts

A count says how many there are. None is not shown: a bare "0" beside a
sidebar page is noise, and the page's empty state already says it.
Counted nouns go through `format::count` so they agree with the number
("1 host", "3 hosts").

## Dialogs

Settings is a large dialog (`large_dialog` inside `dialog_layer`):
centred at 880 × 600 (`tokens::layout::DIALOG_*`) over a scrim, a sheet
with a 12 margin below a 900 wide window. Its section list (General,
Terminal, Appearance, Shortcuts, Safes, About) sits at the left; the
section's title stays fixed while its body scrolls. ⌘, or the gear opens
it; Esc, the × or a click on the scrim closes it. The window under it
takes no input and focus stays inside (Tab and ⇧Tab wrap round the
fields, `tero_ui::focus::cycle`), returning where it was on close. It
opens with a 140 ms fade and a scale from 0.97.

## First run

A first start (no safe file, nothing to move from before safes) fills
the window with two halves (`components::firstrun::screen`): the step at
the left, in a `firstrun::COLUMN` (440) column centred in its half and
scrolling when the window is short (`centered_fit`); at the right, on a
Panel, a picture of what the step makes (`firstrun::scene`), drawn from
what was typed. The top band moves the window as the title bar does. A
locked safe uses the same halves (`firstrun::split`) with the safe's
picture. Reasons: docs/design/onboarding.md.

| Step | Left | Picture | Main button |
|---|---|---|---|
| Welcome | logo, title (HERO, 30), three feature lines | three session cards, the front one at a prompt | Get started (Lg) |
| Safe | progress 1 of 3; name, password with meter, again, remember, acknowledgement | the safe, with the typed name | Create safe (Back to Welcome) |
| Hosts | progress 2; hosts and keys found in the ssh folder, each a `choice_row` | the hosts picked, ticked; `~/.ssh` and "No hosts to bring in" when none | Add N hosts and M keys, or Skip |
| Look | progress 3; theme segments, six scheme swatches, text size | a Night and a Day terminal | Continue |
| Ready | logo, title (HERO), four shortcuts from the keymap | the session connected, with a success tick | Open Tero (Lg) |

- Titles: HERO (30) on Welcome and Ready, DISPLAY (26) on the steps,
  UI_BOLD; one body line under each, TITLE_GAP (8) apart; parts
  SECTION (24) apart.
- Progress (`firstrun::progress`): one PILL_W × PILL_H pill per step,
  lit in the accent up to the current one, and "Step 2 of 3 · Hosts".
- Buttons: Back at the left, the main button at the right, under the
  last field; Welcome and Ready have one Lg button.
- Forward only once the safe exists: Hosts and Look have no Back.
- Return presses the main button when it is enabled; Esc and the app's
  shortcuts do nothing; Tab goes round the step.
- Password meter (`segment_meter`, four segments): empty is neutral,
  too short or guessable is Danger (1), Fair is Warning (2), Good and
  Strong are Success (3, 4). The rule lives in `tero_core::password`
  and is the same in Settings › Safes › Set password.
- Caps Lock shows as a warning note under the password field.
- Pictures follow "No generic look": theme colours only, one hairline
  (`firstrun::HAIRLINE`), true type, no decoration.
- Parts: `firstrun::{Step, screen, split, head, progress, scene}`,
  `segment_meter` (`MeterSegment`), `notice` (`Notice(Tone)`),
  `choice_row`, `feature_line`, `shortcut_line`, `TextField::reveal` and
  `::note`, `check_maybe`. Gallery: "First run".
- Reasons and sources: docs/research/onboarding.md.

## AI layer

AI surfaces use the same surfaces, type, accent and buttons as every
other screen. Two rounds with glow, gradients and chat bubbles were
rejected (2026-12-18): in a terminal they read as decoration and
fight the content. What marks AI is small and consistent instead.
Reasons and patterns: research/ai-ui-patterns.md.

**Where it lives.** Between the lines of the terminal, under what it is
about. Nothing docks, floats or opens beside it, and the shell's size
never changes. Plan and rules: design/ai-v0.3.md.

**Parts** (`components::thread`, `components::inline`, `components::markdown`):

| Part | What it is |
| --- | --- |
| The line (`rail`, `turn`, `turn_mark`) | 2 px at the terminal's left edge, the accent at low strength, joining every turn of one conversation, the real commands and their output included. Its marks stand in a 12 px column, which leaves 4 px to the text: a dot where it begins, the sparkle for an answer, a check or a cross for a command that ended. |
| `AskedLine` | A question that was asked: the prompt line itself, in the terminal's font, the sparkle where `$` was. A press folds the conversation to this line, with what came of it. |
| `answer_words` | An answer on the terminal's own background, no card and no band, starting where the terminal's text starts; one column of `prose::MEASURE`. Who wrote it and Copy show under the pointer. |
| `NextStep` | The command it suggests, on the prompt line, on the `band` colour: Copy, Edit, Not now, Run. Under it the risk and why. One that asks first asks in the same place. Off the prompt it stands quietly under its answer. |
| `AskLine`, `Sees`, `Seen` | The prompt line taking a question, with what the model can see, a meter of its room, and the list of it. |
| `turn_working`, `turn_preview`, `turn_failed` | What stands in an answer's place while the model works, before a cloud request goes, and when none came. |
| `markdown` | Headings, lists, tables, quotes, coloured code. Its text is selected like the terminal's. |
| `fix_hint`, `ask_hint`, `go_on_hint` | One quiet line each: a failed command, how to ask, and the last conversation on this host. |

All of them are drawn in the terminal's own scheme (`Theme::in_terminal`),
whatever the app's look is.

**Rules**

- **No glow, gradient, bubble or AI-only colour.** Accent only, on the
  marks, the line, the caret and the shimmer.
- **No Send button.** Return asks; keys are shown as keys, and can be
  pressed. Only Run is a filled button, and only one at a time: the one
  ⌘Return runs.
- **One band at a time:** only what waits for you at the prompt (a
  question or a step) stands on the `band` colour.
- **State is a word, never a colour alone:** Done, Exit 1, Not run.
- **Motion only while the model works,** and only the shimmer and the
  fade-in. Values in `tokens::ai` (shimmer 1.6 s, fade-in 0.18 s, 30 fps).
- **Motion is drawn from the app's clock `t`** through pure functions
  (`theme::ai::motion`, tested). The app asks for frames only while a
  model works and is on screen, so it costs nothing at idle. Under
  Reduce Motion `t` stays fixed and no frames are asked for.
- **Real content in the gallery:** commands, errors and logs as they
  appear on a server.
- **Words stay plain:** no "magic", and no greeting.

## Staying connected

Parts for a session whose connection comes and goes, and for what a
session did out of sight (plan: design/stay-connected-v0.3.md; gallery
page "Staying connected"). They are built from parts Tero already has,
so they read as Tero's own: the connecting screen's route, the status
dot's box, the scheme's own colours.

| Part | What it is |
| --- | --- |
| `activity` (`Activity`) | One rule: **rings are what is still going on, dots are what happened.** Running is a ring in the dot's box with a quarter turning slowly (1.8 s; resting at the top under reduced motion); with progress the ring fills clockwise from the top in the progress's tone. Waiting for you (warning, with a halo), failed (danger), rang (accent), done (success), new output (muted) are dots. Each has its words (`Activity::words`), shown as the tooltip. |
| `ChromeTab::activity` | A tab at rest shows the most pressing mark in its close button's place; the button covers it under the pointer. The tab in front shows none: its pane is in view. |
| `progress_line` (`Progress`) | 2 px along the top of the pane in front: the accent filled to the amount, danger when failed, warning when paused, and a 30 % segment sweeping (1.6 s) when busy with no amount. |
| `route_line` | The connecting screen's route in one line: extra-small tiles joined by 32 px stretches, names in tooltips. A reached stretch is the accent, a failed one danger, the one being reached carries the travelling pulse; stops not reached are quiet tiles. |
| `session_bar` | The foot of a pane that isn't live, under a hairline that joins it to the terminal, the control height plus 8 above and below: the lead (`route_line`, or a quiet tile when the way doesn't matter), body text in the secondary colour, a field, then the actions. It shows only while no shell is attached, so it never resizes a program. |
| `session_divider` | Between output from before a reconnect and after it: small muted words at the left, then a hairline. |
| `session_question` + `glimpse` | A program's question over the foot of a live terminal: a raised card at the bottom right that hugs its answers, up to 480, with a sunken code strip showing what it concerns (the first 3 lines with words; "and N more lines" under them in the UI type). |
| `marked_setting_row` | A settings row led by the mark it is about (the notification rows), so the row shows its meaning. |
| `highlight_list` (`Hue`) | Highlight words drawn on the scheme's own background, each in its colour as it will look; the scheme's red, yellow, green and blue as 12 px dots beside it, the chosen one ringed (2 px, a 2 px gap) in the scheme's text colour. |

## Motion

`tokens::motion`: 120 ms for hover and press, 180 ms for panels and
menus, 260 ms for larger moves, one ease-out curve. A drag resting on a
tab for 400 ms brings it to the front (Finder's spring-loading).
Nothing animates while nothing changes. When macOS has Reduce motion on
(read from NSWorkspace into `tokens::motion::set_reduced`), fades and
scales jump to their end. Off-screen drawing always draws the settled
frame.

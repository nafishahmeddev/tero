# Tero UX backlog

What Tero still lacks, in Tero's own terms. Each item names what the user
can do once it is built. Tick an item when it is built, tested and seen in
the running app. Priority: H (daily use), M (often), L (now and then).

## Safes (the encrypted store of hosts, keys and snippets)

- [ ] M Keep the connection log inside each safe, so host addresses are not in a plain file.

- [x] H Several safes (Personal, Work), each its own encrypted file;
      switcher at the top of the sidebar; open a safe from a file so it
      can live in a synced folder or a git repository.
- [x] H Rename the old store to "Safe" everywhere, migrating existing data.
- [ ] M Move or copy hosts to another safe from their menu (moving is
      built; copying is not offered yet).
- [ ] L Back up and restore a safe.

## Look

- [x] M Keycaps: ⌘ ⌥ ⇧ ⌃ came from a fallback font and sat small and
  high. Figtree's cuts now carry them (from JetBrains Mono, sized to the
  cap height); `every_keycap_is_drawn_by_the_ui_font` guards it.

## Hosts

- [x] M Select several hosts (⌘-click, ⇧-click) and drag them onto a group.
- [ ] M Groups inside groups (a parent group field).
- [ ] M Connect to every host of a group at once, from the group's menu.
- [ ] M A group tile of Tero's own design.
- [ ] L Environment variables per host (sent on connect).
- [ ] M A snippet to run once the shell opens, per host.
- [ ] L Agent forwarding per host.
- [ ] L A SOCKS5 / HTTP proxy per host (needs core support).
- [ ] L Identities: a saved username with its password or key, picked in
      the host editor.

## Keys

- [ ] M Add a key by dropping its file or pasting it.
- [ ] M Send a public key to a host (appends to authorized_keys).
- [ ] M "New key" as a split button: generate, import, from ~/.ssh.
- [ ] L Certificates and security keys (FIDO2 through the agent); see
      docs/research/ssh-auth.md.

## Port forwarding

- [ ] M Double-click a rule to start or stop it.

## Sessions

- [x] M Workspaces: save a tab's split layout and open it again (⌘S).
- [x] M Focus mode: one pane large, the others a row of tabs (⌘⇧M).
- [ ] M Pane head actions: broadcast and focus mode, close in its menu.
- [ ] M Tab status: new output, waiting for input, failed.
- [ ] L A quiet glyph on each tab for its kind (SSH, local, SFTP).
- [ ] M Snippets in the side panel: paste or run on hover; run in every
      pane.
- [ ] M A connection history tab in the session side panel.
- [ ] M A host picker when a new tab opens.

## SFTP

- [x] M Review both panes and transfers in Night and Day.
- [x] M Show hidden files; type a path; click the path to refresh.
- [x] M Drag between panes; "Copy to the other side" in the menu.
- [ ] L Open a remote file and upload it again when it changes.

## Logs

- [ ] M Bookmark a session with a note; sort by date or bookmarks;
      filter by safe; open a log as a tab.

## Window and app

- [ ] M Windows: a local terminal (ConPTY); until then the action should be disabled there, not fail.

- [ ] L A notification history behind a bell in the title bar.
- [ ] L Traffic lights: decide AppKit's placement or an inset token.
- [ ] M Settings: local shell path, SFTP default apps, safes.
- [ ] M Hover and focus states checked on every card and row.

## Design system v2 (own look)

- [x] H Tero's own colours (Sapphire and the Ink surfaces), shapes and
      type scale, reasoned in docs/design-system.md.
- [ ] H Each screen redrawn in the gallery first: title bar and tabs,
      sidebar, host cards and lists, side pane and host editor, session
      side panel, settings, SFTP, connecting, empty states.
- [ ] H Tero's own default dark and light terminal schemes.
- [x] M All UI copy written for Tero.

## Keys (from the terminal shortcuts work, 2026-12-17)

- [ ] Setting: Option acts as Meta on macOS (off by default; see
  docs/research/terminal-shortcuts.md).
- [ ] Rebind shortcuts in Settings (the keymap is data already).
- [ ] Windows: plain Ctrl+C copies when text is selected (a setting).

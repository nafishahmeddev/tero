# UI debt audit (2026-12-18)

Every form, overlay and hand-drawn surface in the app, checked against
the overlay rule (docs/design-system.md, "Overlays") and the design
system. Every item below is fixed; the checks that keep it fixed are at
the end.

## Overlays: where each task opens

| Task | Was | Now | Why |
|---|---|---|---|
| Host: new, edit | Side pane | Side pane | An item of the Hosts list |
| Group: new, rename | Side pane | Side pane | An item of the Hosts page |
| Workspace: rename | Side pane | Side pane | An item of the Hosts page |
| Key: add, generate, details | Side pane | Side pane | Items of the Keychain list |
| Snippet: new, edit | Side pane | Side pane | Items of the Snippets list |
| Port forward: new, details | Side pane | Side pane | Items of the list |
| Known host, log entry: details | Side pane | Side pane | Items of their lists |
| Safe: new, rename, password, open file | Side pane | **Modal, small** | App-level: not about the page behind |
| Safe: unlock | In the locked page | In the locked page | The page is the lock |
| Settings | Large modal | Large modal | App-level |
| Server's new or changed key | Modal | Modal | One decision |
| Password, passphrase, code a server asks | Modal or in the pane | Same | One decision |
| Delete hosts, remove safe, safe changed on disk | Modal | Modal | Confirmation |
| Split picker | Modal | Modal | One pick over the session |
| SFTP: new folder, rename, delete | Modal | Modal | Short focused flows |
| Import ~/.ssh/config (empty safe) | **Opened the New menu at the window's corner** | Imports at once | A direct action; the corner menu was a reported bug |
| New, sort, move, safe switcher, tab list, card ⋯ | Menus | Menus by their control | Quick picks |
| Switching safes | A big tile row at the head of the sidebar, repeating the safe tab's name | **The safe tab's ⌄ in the title bar** | The tab already names the safe; one place, reachable from every screen; the sidebar starts with its pages |

## Debt fixed

| Where | Was | Now |
|---|---|---|
| All modals | Each built its own frame | One `Modal` (title, ×, body, buttons; Sm/Md/Lg) |
| Window layers | Body re-wrapped when something opened over it (lost state) | `Layers`: the page keeps its place; under a modal nothing takes input or focus |
| Menus | Placed anywhere, even over the traffic lights | Kept below the title band and 8 from the edges (`anchor`) |
| Empty-state Import | Menu at a made-up point (0,0) | Direct import |
| Sidebar counts | "0" on some pages, nothing on others | No count for none, on every page |
| Counted nouns | "1 hosts added", "1 items" | `format::count` everywhere |
| Host key fingerprint | Hand-made sunken box | `code_block` |
| Connect error | Hand-made card, text size override | `form_card` + `code_block` + `mono_small` |
| Key fingerprint | Mono with a size override | `mono_small` |
| SFTP file list | Card class + hand padding | `list_card` |
| Session pane | Frame class picked in the view | `pane_frame` |
| Library list view | Hand-made card | `list_card` |

New primitives have a gallery page: Overlays & surfaces (`overlays`).

## Checks that keep it fixed

- `design_lint::the_app_draws_only_with_the_design_system` fails on a
  literal size, gap, corner or `Length::Fixed`, a hand-made colour, a
  text-size override, a surface class set in a view, or a menu opened at
  a made-up point, naming file and line.
- `every_menu_opens_beside_what_opened_it` clicks and right-clicks across
  every safe page (empty and filled) and checks each menu that opens.
  It fails on the old Import button.
- `the_new_host_menu_opens_under_its_button` at five window sizes.
- `new_safe_is_a_modal_that_keeps_tab_inside_and_closes_on_esc_and_scrim`.
- `every_section_heading_lines_up_with_what_it_heads`.

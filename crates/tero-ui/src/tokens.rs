//! Design tokens that do not change between light and dark mode.
//!
//! Tero's own system (v2, docs/design-system.md): a 4 px grid (2 px only
//! inside a component), one control height, icon slots the icon font is
//! stroked for, and text on macOS's 13 pt body.

/// 4-pt spacing scale.
pub mod space {
    pub const XXS: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
    pub const XXXL: f32 = 48.0;

    /// Between small inline items: a field label and its control, a status
    /// dot and its text, an icon and a value.
    pub const INLINE: f32 = 6.0;
    /// Between a leading icon and the text it labels (rows, nav items).
    pub const ICON_GAP: f32 = 8.0;
    /// Between a title and its subtitle in dense rows.
    pub const HAIRLINE: f32 = 1.0;
    /// Between cards in a grid.
    pub const CARD_GAP: f32 = 12.0;
    /// Between actions in a toolbar band.
    pub const TOOLBAR_GAP: f32 = 16.0;
    /// Between the search field and the toolbar in a header band.
    pub const BAND_GAP: f32 = 16.0;
    /// Between a sidebar row's lead column and its label.
    pub const NAV_GAP: f32 = 8.0;
    /// Between sections of a screen ("Groups", "Hosts").
    pub const SECTION_GAP: f32 = 24.0;
    /// Between rows of a theme list.
    pub const THEME_ROW_GAP: f32 = XS;
    /// Between a section's title and its content.
    pub const SECTION_HEAD_GAP: f32 = 16.0;
}

/// Corner radii: Tero is soft but not round. Controls 10, cards and
/// menus 14, panels 20; a thing inside another takes the outer radius
/// less the gap between them, so corners stay concentric.
pub mod radius {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 10.0;
    pub const LG: f32 = 14.0;
    pub const XL: f32 = 20.0;
    pub const FULL: f32 = 999.0;
    /// Picture tiles (OS, group, key).
    pub const TILE: f32 = 10.0;
}

/// Opacities applied to theme colours.
pub mod alpha {
    /// A focused split pane's frame: the accent, softened so it marks
    /// focus without competing with the terminal's own colours.
    pub const FOCUS_FRAME: f32 = 0.6;
    /// Quiet terminal output in a first-run scene (an answer under a
    /// command).
    pub const SCENE_QUIET: f32 = 0.6;
}

/// The AI layer (docs/design-system.md, "AI layer"): the only place
/// glow, gradient and looping motion are allowed. Times in seconds.
pub mod ai {
    /// The shimmer's pass over "Thinking", and its width in letters.
    pub const SHIMMER_CYCLE: f32 = 1.6;
    pub const SHIMMER_BAND: f32 = 3.0;
    /// A streamed character fades in over this.
    pub const FADE_IN: f32 = 0.18;
    /// How many of the newest streamed characters are still fading in.
    pub const TAIL: usize = 12;
    /// The moment of a working block shown still (Reduce Motion, pictures).
    pub const STILL: f32 = 0.8;
    /// The longest command the chip after a request shows, in characters.
    pub const CHIP: usize = 48;
    /// Frames per second while something AI moves; none otherwise.
    pub const FPS: f32 = 30.0;
}

/// First run (`components::firstrun`): its column, its picture and the
/// room between its parts, on the 4 px grid.
pub mod firstrun {
    /// The step's column: a modal's measure, so fields and text read as
    /// one block.
    pub const COLUMN: f32 = super::layout::MODAL_WIDTH;
    /// A scene's design box (`firstrun::scene`): the size it is drawn at
    /// where it is shown on its own (the gallery).
    pub const SCENE_W: f32 = 400.0;
    pub const SCENE_H: f32 = 240.0;
    /// Around the picture in its half of the window.
    pub const PANE_PADDING: f32 = super::space::XXXL;
    /// Least room around the step.
    pub const MARGIN: f32 = super::space::XL;
    /// Between a step's parts: progress, title, form, buttons.
    pub const SECTION: f32 = super::space::XL;
    /// Between a title and its line.
    pub const TITLE_GAP: f32 = super::space::SM;
    /// A step's progress pill.
    pub const PILL_W: f32 = 24.0;
    pub const PILL_H: f32 = 4.0;
    /// A scene's outlines: one hairline.
    pub const HAIRLINE: f32 = 1.0;
}

/// Type scale (logical pixels): macOS's 13 pt body, stepping by about
/// 1.15 each way (11, 12, 13, 15, 17, 20, 26).
pub mod text {
    /// The welcome's title: one step above display.
    pub const HERO: f32 = 30.0;
    pub const DISPLAY: f32 = 26.0;
    pub const TITLE: f32 = 20.0;
    pub const HEADING: f32 = 15.0;
    /// An empty state's title.
    pub const TITLE_SM: f32 = 17.0;
    pub const BODY: f32 = 13.0;
    pub const SMALL: f32 = 12.0;
    pub const CAPTION: f32 = 11.0;
    pub const MONO: f32 = 13.0;
    /// Advance of one JetBrains Mono character, relative to its size.
    pub const MONO_ADVANCE: f32 = 0.6;
    /// The sample text inside a scheme swatch.
    pub const SWATCH_SAMPLE: f32 = 10.0;
    /// Line height of prose-like terminal samples, relative to their size.
    pub const PREVIEW_LINE_HEIGHT: f32 = 1.45;
    /// A model's answer read as prose: a little looser than labels, so a
    /// few sentences read easily in a narrow panel.
    pub const PROSE_LINE: f32 = 1.45;
    /// Default line height of the live terminal, relative to its size.
    pub const TERMINAL_LINE_HEIGHT: f32 = 1.3;
}

/// A model's answer (`components::markdown`).
pub mod prose {
    /// The line through struck text.
    pub const STRIKE: f32 = 1.0;
    /// From a list's mark to its text.
    pub const INDENT: f32 = 20.0;
    /// The line beside a quote.
    pub const QUOTE: f32 = 2.0;
    /// Around a table row's hairline.
    pub const ROW: f32 = 6.0;
    /// The longest line read comfortably, about 90 letters.
    pub const MEASURE: f32 = 720.0;
    /// The most a question named in a line of other words takes: half that.
    pub const QUESTION: f32 = MEASURE / 2.0;
    /// Inside a suggested command's well: its buttons carry the room.
    pub const COMMAND: iced::Padding = iced::Padding {
        top: 6.0,
        right: 8.0,
        bottom: 6.0,
        left: 12.0,
    };
    /// Inside a code well: its actions line carries the room at the top.
    pub const CODE: iced::Padding = iced::Padding {
        top: 4.0,
        right: 8.0,
        bottom: 12.0,
        left: 12.0,
    };
}

/// The line that joins a conversation down a terminal's edge
/// (`components::thread`), in the room beside the terminal's text.
pub mod rail {
    pub const LINE: f32 = 2.0;
    /// The column its marks stand in, at the terminal's edge: a mark's
    /// width, which leaves 4 px to the terminal's text.
    pub const WIDTH: f32 = super::icon::XS;
    /// The dot it begins with, beside the question.
    pub const START: f32 = 6.0;
    /// From the top of what the model says to the middle of its first
    /// line, where the mark stands.
    pub const WORDS_MIDDLE: f32 = 18.0;
    /// The context meter: width and height.
    pub const METER: [f32; 2] = [48.0, 4.0];
}

/// Icon sizes.
///
/// Icons are Lucide line drawings. A line drawing reads larger than a
/// filled glyph of the same size (its outline reaches the edge of the
/// grid), so each slot sits a step below where a filled set would: an
/// icon next to a label is no taller than the label's cap height plus its
/// ascender, and a lone icon is smaller than the control it sits in by
/// at least half. The font holds an outline stroked for every size here,
/// all with lines of about 1.5 px (docs/design-system.md, "Icons").
pub mod icon {
    /// Inside a chip or a path: a tag's ×, a path's separator.
    pub const XS: f32 = 12.0;
    /// Inline with small or body text, and small controls (a pane's ×,
    /// a disclosure sign).
    pub const SM: f32 = 14.0;
    /// Beside a button's label, a menu item's, a list row's.
    pub const MD: f32 = 16.0;
    /// A toast's or a notice's lead.
    pub const LG: f32 = 18.0;
    /// A file-transfer or empty-pane mark.
    pub const XL: f32 = 28.0;
    /// A sidebar page: the label's size plus a step, so the row leads
    /// with it without shouting.
    pub const NAV: f32 = 16.0;
    /// An icon standing alone as a control: toolbar buttons, segmented
    /// views.
    pub const TOOL: f32 = 16.0;
    /// The session side panel's tabs: alone in a 32 px square.
    pub const PANEL_TAB: f32 = 18.0;
    /// A title-bar button: the chrome stays quiet.
    pub const CHROME: f32 = 16.0;
    /// A line icon in a small, card and large tile: just over half the
    /// tile's side (OS marks, filled, use `size::MARK_*`).
    pub const TILE_SM: f32 = 18.0;
    pub const TILE_MD: f32 = 20.0;
    pub const TILE_LG: f32 = 28.0;
    /// Every size the icon font holds an outline for, smallest first. A
    /// slot above must be one of these.
    pub const DRAWN: [f32; 6] = [XS, SM, MD, LG, TILE_MD, XL];
}

/// The keyboard's place: the ring around the control Tab landed on.
pub mod focus {
    /// The ring's line: 2 px, the least a focus mark should be to be seen
    /// (WCAG 2.4.13).
    pub const RING: f32 = 2.0;
    /// The gap between the control and its ring, so the ring reads on any
    /// fill (an accent button, a switch that is on).
    pub const OFFSET: f32 = 2.0;
}

/// Control heights, so buttons, inputs and segments line up.
pub mod control {
    pub const XS: f32 = 24.0;
    pub const SM: f32 = 28.0;
    pub const MD: f32 = 32.0;
    pub const LG: f32 = 40.0;
    /// Every form control (field, select, stepper, segmented) and the
    /// stepper's square buttons: one height, the same as a button, so a
    /// field and its action always line up.
    pub const FIELD: f32 = MD;
    /// A check box's square.
    pub const CHECK: f32 = 16.0;
    /// Where a check box's label starts: a note under it lines up there.
    pub const CHECK_INDENT: f32 = CHECK + super::space::SM;

    /// Horizontal padding of labelled buttons per control size.
    pub const PAD_X_XS: f32 = 8.0;
    pub const PAD_X_SM: f32 = 10.0;
    pub const PAD_X_MD: f32 = 14.0;
    pub const PAD_X_LG: f32 = 18.0;
}

/// One rhythm for every form, card and dialog (the connecting screen's
/// questions, side panes, dialogs, settings): set here, used through
/// `components::form`.
pub mod form {
    use super::space;
    /// Between stacked fields.
    pub const FIELD_GAP: f32 = space::MD;
    /// Between a field's label and the field (and its note under it).
    pub const LABEL_GAP: f32 = space::INLINE;
    /// Between dense label-and-control rows.
    pub const ROW_GAP: f32 = space::SM;
    /// Between the buttons of a button row.
    pub const BUTTON_GAP: f32 = space::SM;
    /// Between a form's grouped sections (the cards of a side pane).
    pub const GROUP_GAP: f32 = space::MD;
    /// Inside a form card.
    pub const CARD_PAD: f32 = space::LG;
    /// Between a form's blocks (a step list and a card, a card and its
    /// buttons below).
    pub const SECTION_GAP: f32 = space::XL;
    /// The least room between two controls side by side or one above the
    /// other: none ever touch. Parts of one control (a stepper's buttons,
    /// a segmented track's choices) keep this much too.
    pub const MIN_GAP: f32 = space::XXS;
}

/// Fixed layout dimensions.
pub mod layout {
    /// The band at the top of the window that holds the macOS traffic
    /// lights: content draws under the transparent title bar, and this band
    /// stays clear and drags the window. No band where the system draws
    /// its own title bar.
    pub const TITLEBAR_HEIGHT: f32 = if cfg!(target_os = "macos") { 32.0 } else { 0.0 };
    /// Room the traffic lights take at the left of the band.
    pub const TRAFFIC_LIGHTS_WIDTH: f32 = 72.0;
    pub const SIDEBAR_WIDTH: f32 = 192.0;
    /// File list columns. The name keeps at least `FILE_NAME_MIN`; the
    /// other columns drop out, least useful first, when they do not fit.
    pub const FILE_NAME_MIN: f32 = 140.0;
    /// Below this width a file pane's send button drops its label.
    pub const FILE_PANE_LABELS_MIN: f32 = 340.0;
    pub const FILE_SIZE: f32 = 76.0;
    pub const FILE_MODIFIED: f32 = 100.0;
    pub const FILE_MODE: f32 = 82.0;
    /// The sidebar at [`crate::Breakpoint::Compact`]: icons only.
    /// Wide enough for the macOS traffic lights above it.
    pub const SIDEBAR_COMPACT_WIDTH: f32 = 80.0;
    /// Window widths where the layout changes (see [`crate::layout`]).
    pub const REGULAR_MIN: f32 = 900.0;
    pub const WIDE_MIN: f32 = 1280.0;
    /// The smallest window Tero allows.
    pub const MIN_WINDOW_WIDTH: f32 = 720.0;
    pub const MIN_WINDOW_HEIGHT: f32 = 520.0;
    /// The window at first launch.
    pub const START_WINDOW_WIDTH: f32 = 1320.0;
    pub const START_WINDOW_HEIGHT: f32 = 840.0;
    /// Widest a host or group card gets: the grid adds a column first.
    pub const CARD_MAX_WIDTH: f32 = 320.0;
    /// A safe card: 20 columns of the grid, two to a line at the start
    /// window, as many as fit wider.
    pub const CARD_WIDTH: f32 = 320.0;
    /// The toolbar band of a safe page: a control with 8 above and below.
    pub const TOOLBAR_BAND: f32 = 48.0;
    /// A search field in a toolbar band.
    pub const TOOLBAR_SEARCH: f32 = 320.0;
    pub const TAB_HEIGHT: f32 = 38.0;
    /// The search field at the top of a screen.
    pub const SEARCH_HEIGHT: f32 = 36.0;
    /// The window chrome band (AppKit's unified title bar, which centres
    /// the traffic lights in it) and the tabs on it.
    pub const CHROME_HEIGHT: f32 = 52.0;
    pub const CHROME_TAB_HEIGHT: f32 = 32.0;
    /// Session tabs are sized to their title between these.
    pub const CHROME_TAB_MAX: f32 = 224.0;
    pub const CHROME_TAB_MIN: f32 = 160.0;
    /// How narrow session tabs get before the strip scrolls.
    pub const CHROME_TAB_SQUEEZE: f32 = 112.0;
    /// Width of the safe and SFTP tabs' labels, at most.
    pub const CHROME_LABEL_MAX: f32 = 160.0;
    /// Free chrome kept after the tabs, to drag the window by.
    pub const CHROME_FREE_MIN: f32 = 80.0;
    /// The veil behind a session tab's close button under the pointer:
    /// the button, its inset, and a fade as long again as the button.
    pub const CHROME_CLOSE_VEIL: f32 =
        2.0 * super::size::CHROME_CLOSE + super::inset::CHROME_TAB_RIGHT;
    /// Where the veil turns solid, as a share of its width: the fade
    /// ends where the button begins.
    pub const CHROME_VEIL_SOLID: f32 = 0.4;
    /// A safe or SFTP segment inside the home control's track.
    pub const CHROME_SEGMENT_HEIGHT: f32 = CHROME_TAB_HEIGHT - 2.0 * super::inset::CHROME_HOME;
    /// The least room between a toolbar band's left and right groups.
    pub const BAND_GAP: f32 = super::space::XL;
    /// The soft edge over a scrolled tab strip, showing more tabs lie
    /// past it.
    pub const CHROME_FADE: f32 = 24.0;
    /// A single tab inside the tab strip.
    pub const TAB_ITEM_HEIGHT: f32 = 30.0;
    pub const NAV_ITEM_HEIGHT: f32 = 32.0;
    /// Every sidebar row's lead column, its glyph on the left edge, so
    /// glyphs and labels share one grid.
    pub const NAV_SLOT: f32 = super::size::TILE_XS;
    /// Between sidebar rows.
    pub const NAV_SPACING: f32 = 4.0;
    /// A modal's widths: a confirmation (sm), a short form (md), a form
    /// with a list or a long note (lg).
    pub const MODAL_SM_WIDTH: f32 = 380.0;
    pub const MODAL_WIDTH: f32 = 440.0;
    /// The large dialog (Settings): room for a section list and a
    /// two-column form beside it, under 900 px of a 1280 window.
    pub const DIALOG_WIDTH: f32 = 880.0;
    pub const DIALOG_HEIGHT: f32 = 600.0;
    /// The least window kept clear around the large dialog.
    pub const DIALOG_MARGIN: f32 = super::space::XXL;
    /// Below this window width the large dialog becomes a sheet that
    /// nearly fills the window.
    pub const DIALOG_SHEET_BELOW: f32 = 900.0;
    /// The window kept clear around the sheet.
    pub const DIALOG_SHEET_MARGIN: f32 = super::space::MD;
    /// The large dialog's section list.
    pub const DIALOG_NAV_WIDTH: f32 = 200.0;
    /// Wide dialogs (the host editor).
    pub const MODAL_WIDE_WIDTH: f32 = 540.0;
    /// The first-run card: a wide modal, so three scheme swatches sit
    /// side by side.
    pub const SETUP_WIDTH: f32 = MODAL_WIDE_WIDTH;
    /// Least room around the first-run card in a small window.
    pub const SETUP_MARGIN: f32 = super::space::XL;
    /// Tallest a first-run list (hosts or keys found) gets before it
    /// scrolls: five two-line rows, so a sixth shows it scrolls.
    pub const SETUP_LIST_HEIGHT: f32 = 256.0;
    /// Right-hand panels: session snippets/tunnels.
    pub const SIDE_PANEL_WIDTH: f32 = 300.0;
    /// Tallest the text about to be sent gets before it scrolls: about
    /// ten lines of small monospace, enough to judge what goes.
    pub const SENT_PREVIEW_HEIGHT: f32 = 200.0;
    /// From this width a suggested command puts its actions beside what
    /// it does instead of under it: room for the note and three buttons.
    pub const ANSWER_WIDE: f32 = 560.0;
    /// The label column of a dense field row (side panel).
    pub const FIELD_LABEL_WIDTH: f32 = 72.0;
    /// Right-hand detail panel on the hosts screen.
    pub const DETAIL_PANEL_WIDTH: f32 = 320.0;
    /// The pane where hosts, keys and snippets are made and edited.
    pub const SIDE_PANE_WIDTH: f32 = 360.0;
    /// Longest comfortable line for prose and error blocks.
    pub const READABLE_WIDTH: f32 = 560.0;
    /// Short explanatory text under an icon (empty and error states).
    pub const NOTE_WIDTH: f32 = 320.0;
    /// Height of the area an empty state fills inside a page.
    pub const EMPTY_STATE_HEIGHT: f32 = 360.0;
    /// The transfer queue never takes more than this from the file panes.
    pub const TRANSFERS_MAX_HEIGHT: f32 = 220.0;
    pub const TOAST_WIDTH: f32 = 340.0;
    /// The password field in the line under a terminal that waits for
    /// one to reconnect.
    pub const SESSION_BAR_FIELD: f32 = 240.0;
    /// The widest a question a program raised gets over its terminal:
    /// its words and three answers on one line.
    pub const SESSION_QUESTION_MAX: f32 = 480.0;
    /// The foot under a terminal that isn't live: the control height and
    /// a small gap above and below.
    pub const SESSION_FOOT: f32 = super::control::FIELD + 2.0 * super::space::SM;
    /// Scrolling list inside a picker dialog.
    pub const PICKER_HEIGHT: f32 = 320.0;
    /// A column of setting rows at its widest.
    pub const SETTINGS_WIDTH: f32 = 720.0;
    /// The rendered terminal inside a scheme swatch.
    pub const SWATCH_PREVIEW_HEIGHT: f32 = 60.0;
    /// A scheme thumbnail in a theme row: 16:10, a terminal's shape.
    pub const THUMB_WIDTH: f32 = 64.0;
    pub const THUMB_HEIGHT: f32 = 40.0;
    /// A theme row: thumbnail plus its padding.
    pub const THEME_ROW_HEIGHT: f32 = 52.0;
    /// A panel row that opens a sub-page ("Font ›").
    pub const PANEL_LINK_HEIGHT: f32 = 32.0;
    /// A small terminal sample (settings preview).
    pub const PREVIEW_HEIGHT: f32 = 120.0;
    /// Thickness of a scrollbar's thumb.
    pub const SCROLLBAR: f32 = 4.0;
    /// Space on each side of a scrollbar.
    pub const SCROLLBAR_MARGIN: f32 = 3.0;
    /// Room kept clear for the overlay scrollbar, so content never sits
    /// under it and nothing shifts when it appears.
    pub const SCROLL_GUTTER: f32 = SCROLLBAR + 2.0 * SCROLLBAR_MARGIN;
    /// Smallest height a split terminal pane may take.
    pub const PANE_MIN_HEIGHT: f32 = 160.0;
    /// One step of a connection in progress.
    pub const STEP_ROW_HEIGHT: f32 = 24.0;
    /// The connecting view's column.
    pub const CONNECT_WIDTH: f32 = 400.0;
    /// A stop's label under its tile on a route.
    pub const ROUTE_LABEL: f32 = 72.0;
    /// A stretch of the one-line route under a terminal: room for a
    /// 16 px line and the pulse between its gaps.
    pub const ROUTE_LINE_LINK: f32 = 32.0;
    /// A split pane's head row: one control high.
    pub const PANE_HEADER_HEIGHT: f32 = 32.0;
    /// Key column in key/value detail lists.
    pub const KEY_COLUMN_WIDTH: f32 = 84.0;
    /// Context and overflow menus.
    pub const MENU_WIDTH: f32 = 240.0;
    /// One row of a menu.
    pub const MENU_ITEM_HEIGHT: f32 = 28.0;
    /// Keep floating menus this far from the window edge.
    pub const MENU_MARGIN: f32 = 8.0;
    /// The highest a menu may start: the foot of the title band's
    /// controls (they sit on the band's centre line), so no menu covers
    /// the window's buttons or the tabs.
    pub const MENU_TOP: f32 = (CHROME_HEIGHT + CHROME_TAB_HEIGHT) / 2.0;
}

/// Drag and drop.
pub mod drag {
    /// How far the pointer travels with the button held before a press
    /// becomes a drag, so a click never moves anything.
    pub const THRESHOLD: f32 = 4.0;
    /// The ghost chip sits this far below and right of the pointer.
    pub const GHOST_OFFSET: f32 = 14.0;
    /// Gap between a drop zone's highlight and the target's edge.
    pub const ZONE_INSET: f32 = super::space::XS;
    /// Width of the insertion marker between tabs.
    pub const MARKER: f32 = 2.0;
    /// The share of a pane, around its centre, that means "swap" rather
    /// than "split".
    pub const CENTER_SHARE: f32 = 1.0 / 3.0;
}

/// Fixed component sizes.
pub mod size {
    /// The connecting view's progress bar.
    pub const STEP_BAR: f32 = 4.0;
    /// A route's line, and the pulse that runs it.
    pub const ROUTE_LINE: f32 = 2.0;
    pub const ROUTE_PULSE: f32 = 3.0;
    pub const STATUS_DOT: f32 = 8.0;
    /// One icon tab of a panel's tab strip, square.
    pub const ICON_TAB: f32 = 32.0;
    /// The Sapphire line along the foot of the session tab in front.
    pub const CHROME_MARKER: f32 = 2.0;
    /// The close button inside a chrome tab.
    pub const CHROME_CLOSE: f32 = 20.0;
    /// The ring a running command shows in its status dot's place.
    pub const ACTIVITY_RING: f32 = 1.5;
    /// The progress line along the top of the pane in front.
    pub const PROGRESS_LINE: f32 = 2.0;
    /// A colour to choose (a highlight's), and the ring round the chosen
    /// one, in the scheme's text colour.
    pub const COLOUR_DOT: f32 = 12.0;
    pub const COLOUR_DOT_RING: f32 = 2.0;
    /// The halo around a live or working status dot, each side.
    pub const STATUS_RING: f32 = 3.0;
    /// The card-coloured ring that cuts a badge dot out of its tile.
    pub const BADGE_CUTOUT: f32 = 2.0;
    /// Tiles: in a dense row, in a list, on a card.
    pub const TILE_XS: f32 = 24.0;
    /// An OS mark in a dense-row tile.
    pub const MARK_XS: f32 = 18.0;
    /// An OS mark in a small, card and large tile: filled logos, a step
    /// larger than a line icon in the same tile.
    pub const MARK_SM: f32 = 20.0;
    pub const MARK_MD: f32 = 24.0;
    pub const MARK_LG: f32 = 28.0;
    pub const TILE_SM: f32 = 32.0;
    pub const TILE_MD: f32 = 40.0;
    /// Empty states.
    pub const TILE_LG: f32 = 56.0;
    pub const AVATAR_SM: f32 = 28.0;
    pub const AVATAR_MD: f32 = 36.0;
    pub const AVATAR_LG: f32 = 56.0;
    /// Height of an on/off switch.
    pub const SWITCH: f32 = 18.0;
    /// The mark at the top of the sidebar.
    pub const LOGO_SIDEBAR: f32 = 28.0;
    /// The mark that opens the first-run welcome: an empty state's tile.
    pub const LOGO_SETUP: f32 = TILE_LG;
    /// A meter's segments (password strength): the progress bar's weight.
    pub const METER: f32 = STEP_BAR;
    /// The bottom row of a host card (tags or details), so every card in
    /// a grid row is the same height.
    pub const CARD_FOOT: f32 = 22.0;
    /// The strip of ANSI hues at the foot of a scheme swatch.
    pub const SWATCH_STRIP: f32 = 4.0;
    /// Bars in a scheme thumbnail.
    pub const THUMB_BAR: f32 = 4.0;
    /// A keycap's height in a shortcut list.
    pub const KEYCAP: f32 = 24.0;
    /// A selection ring (theme previews).
    pub const RING: f32 = 2.0;
    /// The title line of a panel section.
    pub const SECTION_HEAD: f32 = 24.0;
    /// One dense label-and-control line.
    pub const FIELD_ROW: f32 = 32.0;
}

/// Widths for controls that should not stretch.
pub mod field {
    /// Port numbers.
    pub const PORT: f32 = 110.0;
    /// The value between a stepper's buttons.
    pub const STEPPER_VALUE: f32 = 52.0;
    /// A value set inside a sentence ("SSH on [22] port").
    pub const INLINE: f32 = 64.0;
    /// The typing room after a tag field's chips.
    pub const TAG_DRAFT: f32 = 120.0;
    /// Short values (a listen port with its label).
    pub const SHORT: f32 = 140.0;
    /// Pickers and medium values.
    pub const MEDIUM: f32 = 260.0;
}

/// Inner padding of components as `[vertical, horizontal]`.
/// Lists: every row the same height, its tile or icon in a lead column
/// of one width, so titles, subtitles and trailing marks line up from
/// row to row and from page to page.
pub mod list {
    /// A list row: a small tile with 8 above and below.
    pub const ROW_HEIGHT: f32 = super::size::TILE_SM + 2.0 * super::space::SM;
    /// The lead column: a small tile's width; a bare icon is centred in it.
    pub const LEAD: f32 = super::size::TILE_SM;
}

pub mod inset {
    /// For a field that stands on a line of text.
    pub const NONE: f32 = 0.0;
    /// Inside a field: text centred in [`super::control::FIELD`].
    pub const FIELD: [f32; 2] = [7.0, 12.0];
    pub const ROW: [f32; 2] = [6.0, 12.0];
    pub const FILE_ROW: [f32; 2] = [6.0, 10.0];
    pub const BADGE: [f32; 2] = [2.0, 6.0];
    pub const PILL: [f32; 2] = [2.0, 8.0];
    pub const KBD: [f32; 2] = [1.0, 5.0];
    /// A keycap in a shortcut list.
    pub const KEYCAP: [f32; 2] = [0.0, 7.0];
    pub const CHIP: [f32; 2] = [4.0, 8.0];
    /// Around `code` and a masked secret inside running text. A span's
    /// fill takes no room of its own, so it stays within the space and
    /// the punctuation beside it.
    pub const CODE_SPAN: [f32; 2] = [0.0, 2.0];
    pub const SEGMENT: [f32; 2] = [4.0, 12.0];
    /// Inside a swatch's rendered terminal.
    pub const SWATCH_PREVIEW: [f32; 2] = [8.0, 8.0];
    /// Inside a scheme thumbnail.
    pub const THUMB: [f32; 2] = [6.0, 6.0];
    /// Around a theme row's content.
    pub const THEME_ROW: f32 = 6.0;
    /// Around the tab switch at the top of a side panel.
    pub const PANEL_HEAD: [f32; 2] = [8.0, 12.0];
    /// Around the session side panel: under the chrome, the pane margin
    /// at the window's right and bottom, none at the left where the
    /// pane's own margin already is.
    pub const SIDE_PANEL: iced::Padding = iced::Padding {
        top: 0.0,
        right: 8.0,
        bottom: 8.0,
        left: 0.0,
    };
    /// The side pane's title row, body and pinned footer.
    pub const PANE_HEAD: [f32; 2] = [12.0, 16.0];
    pub const PANE_BODY: [f32; 2] = [12.0, 16.0];
    pub const PANE_FOOT: [f32; 2] = [12.0, 16.0];
    /// The quick-connect bar.
    pub const QUICK_CONNECT: [f32; 2] = [8.0, 12.0];
    /// Inside a tall form field.
    pub const FIELD_TALL: [f32; 2] = [10.0, 12.0];
    /// Around a main screen's content.
    pub const SCREEN: [f32; 2] = [24.0, 32.0];
    /// Inside a header band (search and toolbar above a screen).
    pub const BAND: [f32; 2] = [8.0, 8.0];
    /// The toolbar row inside a header band, beyond the band's own inset.
    pub const BAND_TOOLBAR: [f32; 2] = [0.0, 4.0];
    /// Inside the sidebar, above and below its content.
    pub const SIDEBAR_Y: f32 = 12.0;
    /// Inside the sidebar, at its sides; holds the scrollbar on the right.
    pub const SIDEBAR_X: f32 = 12.0;
    /// Around the chips of a tag field.
    pub const TAGS: [f32; 2] = [2.0, 6.0];
    /// Around a side panel's page.
    pub const PANEL_BODY: [f32; 2] = [12.0, 12.0];
    /// A panel list title's inset, level with the tiles' own padding.
    pub const PANEL_TITLE: f32 = 2.0;
    /// The name under a swatch.
    pub const SWATCH_LABEL: [f32; 2] = [2.0, 4.0];
    pub const CRUMB: [f32; 2] = [3.0, 6.0];
    pub const TOAST: [f32; 2] = [12.0, 16.0];
    /// The glimpse of text in a program's question: a code strip.
    pub const GLIMPSE: [f32; 2] = [8.0, 12.0];
    /// A highlight word's row, on the scheme's background.
    pub const HIGHLIGHT_ROW: [f32; 2] = [2.0, 8.0];
    pub const STATUS_BAR: [f32; 2] = [6.0, 16.0];
    /// A split pane's head, and its terminal below it: one left edge.
    pub const PANE_HEADER: [f32; 2] = [0.0, 12.0];
    /// A row in a settings card; the card gives the sides.
    pub const SETTING_ROW: [f32; 2] = [12.0, 0.0];
    /// A settings card: the same 16 on every side.
    pub const SETTINGS_CARD: [f32; 2] = [16.0, 16.0];
    /// Horizontal padding of sidebar items and captions.
    pub const NAV_X: f32 = 12.0;
    /// Compact cards (host tiles).
    pub const CARD_COMPACT: f32 = 14.0;
    /// Host and group cards.
    pub const CARD: [f32; 2] = [12.0, 12.0];
    /// Around the rows inside a list's card: room for a row's highlight
    /// to sit inside the card's edge.
    pub const LIST_CARD: f32 = super::space::XS;
    /// From a card's right edge to the action shown on hover.
    pub const CARD_ACTION: [f32; 2] = [0.0, 12.0];
    /// A session tab: room for the label on the left, the close button
    /// sits close to the right edge.
    pub const TAB_LEFT: f32 = 12.0;
    pub const TAB_RIGHT: f32 = super::space::XS;
    /// Inside a chrome tab: glyph side, close-button side.
    pub const CHROME_TAB_LEFT: f32 = 12.0;
    pub const CHROME_TAB_RIGHT: f32 = 6.0;
    /// Inside the home control's track, around its segments.
    pub const CHROME_HOME: f32 = super::space::XXS;
    /// Around the chrome's content, left and right.
    pub const CHROME_X: f32 = 12.0;
    /// Padding inside a menu around its rows.
    pub const MENU: f32 = super::space::XS;
    /// Horizontal padding of a menu row.
    pub const MENU_ITEM_X: f32 = 12.0;
}

/// Motion: durations and the one easing curve, so every movement in the
/// app shares a rhythm. Nothing animates while nothing changes: animated
/// parts ask for frames only while they move.
pub mod motion {
    use std::time::Duration;

    /// Hover and press feedback.
    pub const FAST: Duration = Duration::from_millis(120);
    /// A drag resting on a tab this long brings that tab to the front, so
    /// its panes can take the drop (Finder's spring-loading).
    pub const SPRING: Duration = Duration::from_millis(400);
    /// Panels, menus and toasts coming and going.
    pub const BASE: Duration = Duration::from_millis(180);
    /// Larger moves: a pane settling after a drop.
    pub const SLOW: Duration = Duration::from_millis(260);
    /// A dialog opening: a fade with a slight scale-in.
    pub const DIALOG: Duration = Duration::from_millis(140);
    /// The size a dialog grows from as it opens.
    pub const DIALOG_SCALE_FROM: f32 = 0.97;
    /// One beat of a "working" pulse (connecting).
    pub const PULSE: Duration = Duration::from_millis(1400);
    /// One sweep of a progress line that has no amount.
    pub const SWEEP: Duration = Duration::from_millis(1600);
    /// One turn of a running command's ring when it reports no amount:
    /// slow enough to read as "still going", not as "loading".
    pub const SPIN: Duration = Duration::from_millis(1800);
    /// One run of the connecting pulse along a route's line.
    pub const TRAVEL: Duration = Duration::from_millis(1200);

    /// Ease-out cubic: quick start, soft landing. `t` in 0..=1.
    use std::sync::atomic::{AtomicBool, Ordering};

    static REDUCED: AtomicBool = AtomicBool::new(false);

    /// Follow the system's "reduce motion": things appear without
    /// moving. Set once at start by the app.
    pub fn set_reduced(on: bool) {
        REDUCED.store(on, Ordering::Relaxed);
    }

    /// Whether motion is reduced.
    pub fn reduced() -> bool {
        REDUCED.load(Ordering::Relaxed)
    }

    pub fn ease_out(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }
}

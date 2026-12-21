//! Higher-level building blocks composed from tokens, theme and styles.
//!
//! Every component returns an [`Element`](crate::Element) (or a builder that
//! converts into one) so screens read like a declarative layout.

pub mod ai;
mod anchor;
mod answer;
mod avatar;
mod badge;
mod band;
mod brand;
mod breadcrumbs;
mod button;
mod card;
mod centered;
mod check;
mod chrome;
mod connect;
mod dialog;
mod dot;
mod empty_state;
mod file_list;
mod find_bar;
pub mod firstrun;
pub mod onboarding;
pub use find_bar::FindBar;
mod form;
mod ghost;
mod header_band;
mod inline;
mod input;
mod kbd;
mod layers;
pub mod library;
mod list_row;
mod markdown;
mod menu;
mod menu_area;
mod modal;
mod surface;
pub use form::{button_row, code_block, field_row, field_rows, form, form_card};
mod nav;
mod unlock;
pub use unlock::Unlock;
mod page;
mod pane_header;
mod pressable;
mod question;
mod quick_connect;
mod reach;
pub use reach::{Reachable, reachable};
mod highlight;
mod progress_line;
mod route;
mod segmented;
mod select;
mod session_bar;
mod settings;
mod setup;
mod touched;
pub use touched::{shortcuts_pass, touched};
mod side_pane;
mod side_panel;
mod sideways;
mod split_button;
mod steps;
mod swatch;
mod tabs;
mod tag_input;
mod terminal_preview;
mod thread;
pub use thread::{
    ANEW_KEYS, AskLine, AskedLine, NextState, NextStep, Seen, Sees, Turn, answer_words, rail_color,
    turn, turn_failed, turn_mark, turn_preview, turn_words, turn_working,
};
mod tile;
mod titlebar;
mod toast;
mod tooltip;
mod transfer;
pub mod typography;

pub use ai::{attached, mark as ai_mark, thinking};
pub use anchor::anchor;
pub use answer::{Destination, Risk, risk_line, sent_text};
pub use avatar::{AvatarSize, avatar};
pub use badge::{badge, chip, pill, status};
pub use band::{Band, Fold, band};
pub use brand::logo;
pub use breadcrumbs::breadcrumbs;
pub use button::{Button, Size};
pub use card::{card, section};
pub use centered::{centered_fit, centered_scroll};
pub use check::{check, check_maybe};
pub use chrome::{
    ChromeBar, ChromeTab, Strip, StripView, chrome_home, chrome_icon, chrome_toggle,
    chrome_toggle_noted, chrome_unavailable, tab_widths,
};
pub use connect::{
    ChallengeCard, HostKeyCard, SecretCard, challenge_card, host_key_card, secret_card,
};
pub use dialog::{DialogSection, Fit, dialog_layer, large_dialog, opening};
pub use dot::{Activity, Presence, activity, note_dot, presence, presence_badge, status_dot};
pub use empty_state::empty_state;
pub use file_list::{FileColumns, FileKind, FileRow, file_header};
pub use ghost::{drag_ghost, with_ghost};
pub use header_band::header_band;
pub use highlight::{Hue, highlight_list};
pub use inline::{ask_hint, fix_hint, go_on_hint, prompt_hint};
pub use input::{TextField, search_field};
pub use kbd::{kbd, keycaps};
pub use layers::{Layers, layers};
pub use list_row::ListRow;
pub use markdown::{OnCopy, first_words, markdown, markdown_partial};
pub use menu::{MenuEntry, MenuItem, context_menu, menu};
pub use menu_area::{MenuArea, menu_area};
pub use modal::{Modal, ModalSize, dialog, modal};
pub use nav::{NavItem, nav_icon, nav_item, nav_section};
pub use page::{page, scroll, scroll_padded};
pub use pane_header::pane_header;
pub use pressable::Pressable;
pub use progress_line::{Progress, progress_line};
pub use question::QuestionField;
pub use quick_connect::quick_connect;
pub use route::{Hop, Stop, route, route_line};
pub use segmented::{PaneChoice, icon_toggle, pane_switcher, segmented};
pub use select::select;
pub use session_bar::{glimpse, link_hint, session_bar, session_divider, session_question};
pub use settings::{
    compact_setting_row, form_setting, marked_setting_row, setting_row, setting_row_text,
    settings_group, stepper, switch,
};
pub use setup::{choice_row, feature_line, notice, segment_meter, shortcut_line};
pub use side_pane::{SidePane, form_section, inline_field};
pub use side_panel::{
    PanelTab, icon_tabs, panel_disclosure, panel_section, panel_title, side_panel,
};
pub use sideways::sideways;
pub use split_button::{menu_button, menu_picker, split_button};
pub use steps::{StepState, steps};
pub use surface::{list_card, pane_frame};
pub use swatch::{ThemeRow, ThemeSwatch, scheme_thumb, swatch_grid};
pub use tabs::{Tab, tab_bar};
pub use tag_input::{add_tags, tag_input};
pub use terminal_preview::{
    PreviewLine, terminal_flow, terminal_lines, terminal_preview, terminal_preview_styled,
    terminal_selected,
};
pub use tile::{TileSize, quiet_tile, tile, tile_with_presence};
pub use titlebar::titlebar;
pub use toast::toast;
pub use tooltip::tip;
pub use transfer::{Direction, Transfer, TransferState};

mod activity;
pub mod ai;
pub mod ai_thread;
mod brand_study;
mod components;
mod connecting;
mod dialog;
mod forms;
mod foundations;
pub mod onboarding;
mod overlays;
mod patterns;
mod terminal;
pub mod title_bar;

use crate::metrics;
use crate::{Gallery, Message};
use iced::widget::{column, container, row};
use iced::{Length, alignment};
use tero_ui::components::{card, typography};
use tero_ui::{Element, Icon, Theme, tokens};

pub use patterns::ViewMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Brand,
    BrandColors,
    Overview,
    Session,
    Activity,
    Colors,
    Typography,
    Spacing,
    Icons,
    Terminal,
    Buttons,
    Inputs,
    Badges,
    Cards,
    Files,
    Navigation,
    TitleBar,
    Splits,
    Connecting,
    Forms,
    Dialog,
    Overlays,
    Feedback,
    Onboarding,
    Ai,
}

impl Page {
    pub const SECTIONS: &'static [(&'static str, &'static [Page])] = &[
        (
            "PATTERNS",
            &[
                Page::Overview,
                Page::Session,
                Page::Activity,
                Page::Onboarding,
                Page::Ai,
            ],
        ),
        (
            "FOUNDATIONS",
            &[
                Page::BrandColors,
                Page::Colors,
                Page::Typography,
                Page::Spacing,
                Page::Icons,
                Page::Terminal,
            ],
        ),
        (
            "COMPONENTS",
            &[
                Page::Buttons,
                Page::Inputs,
                Page::Badges,
                Page::Cards,
                Page::Files,
                Page::Navigation,
                Page::TitleBar,
                Page::Splits,
                Page::Connecting,
                Page::Forms,
                Page::Dialog,
                Page::Overlays,
                Page::Feedback,
            ],
        ),
    ];

    pub const ALL: &'static [Page] = &[
        Page::Brand,
        Page::BrandColors,
        Page::Overview,
        Page::Session,
        Page::Activity,
        Page::Colors,
        Page::Typography,
        Page::Spacing,
        Page::Icons,
        Page::Terminal,
        Page::Buttons,
        Page::Inputs,
        Page::Badges,
        Page::Cards,
        Page::Files,
        Page::Navigation,
        Page::TitleBar,
        Page::Splits,
        Page::Connecting,
        Page::Forms,
        Page::Dialog,
        Page::Overlays,
        Page::Feedback,
        Page::Onboarding,
        Page::Ai,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::Brand => "Brand",
            Page::BrandColors => "Brand colour study",
            Page::Overview => "Hosts screen",
            Page::Session => "Terminal session",
            Page::Activity => "Staying connected",
            Page::Colors => "Colour",
            Page::Typography => "Typography",
            Page::Spacing => "Spacing & shape",
            Page::Icons => "Icons",
            Page::Terminal => "Terminal look",
            Page::Buttons => "Buttons",
            Page::Inputs => "Inputs & controls",
            Page::Badges => "Badges & status",
            Page::Cards => "Cards & lists",
            Page::Files => "Files & transfers",
            Page::Navigation => "Navigation & tabs",
            Page::TitleBar => "Title bar",
            Page::Splits => "Split & drag",
            Page::Connecting => "Connecting",
            Page::Forms => "Forms",
            Page::Dialog => "Settings dialog",
            Page::Overlays => "Overlays & surfaces",
            Page::Onboarding => "First run",
            Page::Ai => "AI",
            Page::Feedback => "Feedback & dialogs",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Page::Brand => "brand",
            Page::BrandColors => "brand-colors",
            Page::Overview => "hosts",
            Page::Session => "session",
            Page::Activity => "activity",
            Page::Colors => "colors",
            Page::Typography => "typography",
            Page::Spacing => "spacing",
            Page::Icons => "icons",
            Page::Terminal => "terminal",
            Page::Buttons => "buttons",
            Page::Inputs => "inputs",
            Page::Badges => "badges",
            Page::Cards => "cards",
            Page::Files => "files",
            Page::Navigation => "navigation",
            Page::TitleBar => "title-bar",
            Page::Splits => "splits",
            Page::Connecting => "connecting",
            Page::Forms => "forms",
            Page::Dialog => "dialog",
            Page::Overlays => "overlays",
            Page::Onboarding => "onboarding",
            Page::Ai => "ai",
            Page::Feedback => "feedback",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Page::Brand => Icon::JumpHost,
            Page::BrandColors => Icon::Palette,
            Page::Overview => Icon::Grid,
            Page::Session => Icon::Terminal,
            Page::Activity => Icon::Connect,
            Page::Colors => Icon::Palette,
            Page::Typography => Icon::Book,
            Page::Spacing => Icon::Square,
            Page::Icons => Icon::Palette,
            Page::Terminal => Icon::Terminal,
            Page::Buttons => Icon::Zap,
            Page::Inputs => Icon::Edit,
            Page::Badges => Icon::Tag,
            Page::Cards => Icon::List,
            Page::Files => Icon::Files,
            Page::Navigation => Icon::SidePanel,
            Page::TitleBar => Icon::Add,
            Page::Splits => Icon::SplitRight,
            Page::Connecting => Icon::Connect,
            Page::Forms => Icon::Edit,
            Page::Dialog => Icon::Settings,
            Page::Overlays => Icon::Square,
            Page::Onboarding => Icon::Safe,
            Page::Ai => Icon::Sparkle,
            Page::Feedback => Icon::Bell,
        }
    }

    fn description(self) -> &'static str {
        match self {
            Page::Brand => {
                "A symbol, never a wordmark: stacked session cards with a live prompt. Flat, vector, theme-aware."
            }
            Page::BrandColors => {
                "Each candidate brand colour as a full ramp, worn by the same components on Night and Day."
            }
            Page::Overview => "The main hosts screen composed only from design-system components.",
            Page::Session => {
                "A live session: tab strip, terminal surface and the tunnel side panel."
            }
            Page::Activity => {
                "What a tab out of sight says its session did, a program's progress, the line under a terminal while its connection is away, and a question a program raises."
            }
            Page::Colors => {
                "Semantic roles, not raw hex. Every widget asks the theme for a role, so Night and Day re-skin everything."
            }
            Page::Typography => {
                "Figtree for interface, JetBrains Mono for anything a machine wrote."
            }
            Page::Spacing => {
                "A 4-pt spacing scale, a small set of radii and three elevation levels."
            }
            Page::Icons => {
                "Lucide line icons, named for what each icon means and stroked for the size shown (1.5 px lines at 16, 1.75 at 20). No icon is an arrow. Real marks for each operating system."
            }
            Page::Terminal => {
                "Colour schemes, fonts and spacing for the terminal. Set once in Settings, or per host."
            }
            Page::Buttons => {
                "One primary action per surface. Secondary and ghost for everything else."
            }
            Page::Inputs => {
                "Fields, toggles and selection controls share one 32 px control height."
            }
            Page::Badges => "Small, quiet indicators. Colour always carries a meaning.",
            Page::Cards => "Host tiles for browsing, dense rows for files, keys and snippets.",
            Page::Files => {
                "The SFTP browser's parts: a collapsing path, aligned file columns and live transfers."
            }
            Page::Navigation => "Sidebar navigation, session tabs and tooltips.",
            Page::TitleBar => {
                "Any number of tabs: their own width with + right after them while they fit, then shrinking evenly, then a sideways strip with soft edges and a list of every tab. The right-hand buttons never move."
            }
            Page::Splits => {
                "Drop zones, tab reordering and context menus: how panes are split, moved and managed."
            }
            Page::Connecting => {
                "The way to a server lighting up hop by hop, every step with where it stands, and the questions a connection asks in place."
            }
            Page::Forms => {
                "Every form on one rhythm: fields 12 apart, labels 6 above their field, dense rows 8 apart, buttons at the right 8 apart, cards padded 16. No two controls ever touch."
            }
            Page::Dialog => {
                "The large dialog: sections at the left, the section's title fixed over its own scrolling content, a close button at the top right. Centred at 880 × 600 with room around it; a sheet that nearly fills a narrow window. Flat: a scrim, a hairline and a raised surface."
            }
            Page::Overlays => {
                "Where a task opens: the side pane for the page's own items, a centred modal for app-level work and confirmations, a menu by its control for quick picks. And the surfaces screens are built from."
            }
            Page::Feedback => "Toasts, progress, empty states and dialogs.",
            Page::Onboarding => {
                "One card at a time over an empty window. Welcome, then three numbered steps (the safe and its password, hosts found on this Mac, the look), then a few keys to start with."
            }
            Page::Ai => {
                "Explain, Suggest a fix and Ask, drawn with the parts every other screen uses. Answers are text to read or a command to put at the prompt; Tero's own rules rate each command, and nothing runs by itself."
            }
        }
    }
}

pub fn view<'a>(g: &'a Gallery, theme: &Theme) -> Element<'a, Message> {
    let body = match g.page {
        Page::Overview => return patterns::hosts(g),
        Page::BrandColors => return brand_study::page(),
        Page::Session => return patterns::session(theme),
        Page::Activity => activity::page(theme),
        Page::Brand => foundations::brand(),
        Page::Colors => foundations::colors(theme),
        Page::Typography => foundations::typography_page(),
        Page::Spacing => foundations::spacing(),
        Page::Icons => foundations::icons(),
        Page::Terminal => terminal::page(g, theme),
        Page::Buttons => components::buttons(),
        Page::Inputs => components::inputs(g),
        Page::Badges => components::badges(),
        Page::Cards => components::cards(g),
        Page::Files => components::files(),
        Page::Navigation => components::navigation(g),
        Page::TitleBar => title_bar::page(),
        Page::Splits => components::splits(),
        Page::Connecting => connecting::page(),
        Page::Forms => forms::page(),
        Page::Dialog => dialog::page(),
        Page::Overlays => overlays::page(),
        Page::Onboarding => onboarding::page(theme),
        Page::Ai => ai::page(theme),
        Page::Feedback => components::feedback(),
    };
    column![header(g.page), body]
        .spacing(tokens::space::XL)
        .max_width(metrics::PAGE_WIDTH)
        .into()
}

/// The modal demo lives on the Feedback page.
pub fn overlay<'a>(g: &'a Gallery, base: Element<'a, Message>) -> Element<'a, Message> {
    if g.modal_open {
        tero_ui::components::modal(
            base,
            components::host_key_dialog(),
            Message::OpenModal(false),
        )
    } else {
        base
    }
}

pub(crate) fn header_for(page: Page) -> Element<'static, Message> {
    header(page)
}

fn header(page: Page) -> Element<'static, Message> {
    column![
        typography::display(page.title()),
        typography::body(page.description()).size(tokens::text::HEADING)
    ]
    .spacing(tokens::space::SM)
    .into()
}

/// A titled demo block.
pub(crate) fn demo<'a>(
    title: &'a str,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![
        typography::caption(title),
        card(content).width(Length::Fill).padding(tokens::space::XL),
    ]
    .spacing(tokens::space::SM)
    .into()
}

/// Label under a demo item.
pub(crate) fn labelled<'a>(
    item: impl Into<Element<'a, Message>>,
    label: &'a str,
) -> Element<'a, Message> {
    column![
        container(item.into()).height(Length::Shrink),
        typography::small(label),
    ]
    .spacing(tokens::space::SM)
    .align_x(alignment::Horizontal::Left)
    .into()
}

pub(crate) fn hstack<'a>(items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    row(items)
        .spacing(tokens::space::LG)
        .align_y(alignment::Vertical::Center)
        .wrap()
        .into()
}

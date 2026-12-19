//! Tero gallery: a living style guide for `tero-ui`.
//!
//! `cargo run -p tero-gallery` opens it interactively.
//! `cargo run -p tero-gallery -- --screenshot <dir>` renders every page in
//! both themes to PNG files and exits (used for design review / CI).
//! Add `:end` to a slug (`icons:end`) to capture the bottom of a long page,
//! or `:<percent>` (`terminal:60`) for a point in between.

mod metrics;
mod pages;
mod screenshot;
mod sheet;

use iced::widget::{column, container, row, rule, scrollable, space};
use iced::{Length, Size, Task, window};
use tero_ui::components::{logo, nav_item, nav_section, segmented};
use tero_ui::style::container::Class as Box_;
use tero_ui::{Element, Theme, fonts, tokens};

pub use pages::Page;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Night,
    Day,
}

#[derive(Debug, Clone)]
pub enum Message {
    Page(Page),
    Mode(Mode),
    Text(String),
    Password(String),
    Search(String),
    Toggle(bool),
    Check(bool),
    View(pages::ViewMode),
    SelectHost(usize),
    OpenModal(bool),
    Noop,
    Scheme(&'static str),
    Font(usize),
    Screenshot(screenshot::Message),
}

pub struct Gallery {
    pub page: Page,
    pub mode: Mode,
    pub text: String,
    pub password: String,
    pub search: String,
    pub toggle: bool,
    pub check: bool,
    pub view: pages::ViewMode,
    pub selected_host: usize,
    pub modal_open: bool,
    /// Terminal look page: chosen scheme id and bundled font index.
    pub scheme: &'static str,
    pub font: usize,
    theme: Theme,
    shooter: Option<screenshot::Shooter>,
}

impl Gallery {
    fn boot() -> (Self, Task<Message>) {
        let shooter = screenshot::Shooter::from_args();
        let mut g = Self {
            page: Page::Overview,
            mode: Mode::Night,
            text: "prod-api-01".into(),
            password: "hunter2hunter2".into(),
            search: String::new(),
            toggle: true,
            check: true,
            view: pages::ViewMode::Grid,
            selected_host: 1,
            modal_open: false,
            scheme: tero_ui::theme::schemes::MATCH_APP,
            font: 0,
            theme: Theme::night(),
            shooter,
        };
        let task = match &mut g.shooter {
            Some(s) => {
                let shot = s.current();
                g.page = shot.page;
                g.set_mode(shot.mode);
                Task::batch([
                    scroll_page(shot.at),
                    screenshot::start().map(Message::Screenshot),
                ])
            }
            None => Task::none(),
        };
        (g, task)
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.theme = Theme::new(mode == Mode::Night);
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Page(p) => self.page = p,
            Message::Mode(m) => self.set_mode(m),
            Message::Text(t) => self.text = t,
            Message::Password(t) => self.password = t,
            Message::Search(t) => self.search = t,
            Message::Toggle(b) => self.toggle = b,
            Message::Check(b) => self.check = b,
            Message::View(v) => self.view = v,
            Message::SelectHost(i) => self.selected_host = i,
            Message::OpenModal(b) => self.modal_open = b,
            Message::Noop => {}
            Message::Scheme(id) => self.scheme = id,
            Message::Font(i) => self.font = i,
            Message::Screenshot(msg) => {
                let Some(shooter) = &mut self.shooter else {
                    return Task::none();
                };
                return match shooter.update(msg) {
                    screenshot::Next::Show(shot) => {
                        self.page = shot.page;
                        self.modal_open = shot.page == Page::Feedback;
                        self.set_mode(shot.mode);
                        Task::batch([
                            scroll_page(shot.at),
                            screenshot::settle().map(Message::Screenshot),
                        ])
                    }
                    screenshot::Next::Task(t) => t.map(Message::Screenshot),
                    screenshot::Next::Exit => iced::exit(),
                };
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let content = pages::view(self, &self.theme);
        let body = row![
            self.sidebar(),
            rule::vertical(1),
            container(
                scrollable(
                    container(content)
                        .padding([tokens::space::XXL, tokens::space::XXXL])
                        .width(Length::Fill)
                )
                .id(PAGE_SCROLL)
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .class(Box_::App),
        ];
        let base = container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .class(Box_::App);
        pages::overlay(self, base.into())
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let brand = logo(tokens::size::LOGO_SIDEBAR);

        let mut nav = column![].spacing(tokens::space::XXS);
        for (section, pages) in Page::SECTIONS {
            nav = nav.push(space().height(tokens::space::MD));
            nav = nav.push(nav_section(section));
            nav = nav.push(space().height(tokens::space::XS));
            for p in *pages {
                nav = nav.push(nav_item(
                    p.icon(),
                    p.title(),
                    self.page == *p,
                    Message::Page(*p),
                ));
            }
        }

        let theme_switch = segmented(
            &[(Mode::Night, "Night"), (Mode::Day, "Day")],
            self.mode,
            Message::Mode,
        );

        container(
            column![brand, scrollable(nav).height(Length::Fill), theme_switch]
                .spacing(tokens::space::LG)
                .height(Length::Fill),
        )
        .padding([tokens::space::XL, tokens::space::MD])
        .width(tokens::layout::SIDEBAR_WIDTH)
        .height(Length::Fill)
        .class(Box_::Panel)
        .into()
    }

    fn theme(&self) -> Theme {
        self.theme.clone()
    }
}

/// The page's scroll area, so screenshot mode can show its end.
const PAGE_SCROLL: &str = "page";

/// Show the page `at` percent of the way down.
fn scroll_page<T: Send + 'static>(at: u8) -> Task<T> {
    let y = f32::from(at) / 100.0;
    iced::widget::operation::snap_to(
        PAGE_SCROLL,
        iced::widget::scrollable::RelativeOffset { x: 0.0, y },
    )
}

/// `--page-sheet <dir> [scale] [slug ...]`: each page (all, or the slugs
/// named) drawn off screen, whole, Night and Day, at `scale` (2 for
/// Retina), into `<slug>-<night|day>@<scale>x.png`.
fn page_sheet(
    dir: &std::path::Path,
    scale: f32,
    slugs: &[String],
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let mut canvas = tero_ui::headless::Canvas::new().ok_or("no software renderer")?;
    let (mut g, _) = Gallery::boot();
    for page in Page::ALL {
        if !slugs.is_empty() && !slugs.iter().any(|s| s == page.slug()) {
            continue;
        }
        for mode in [Mode::Night, Mode::Day] {
            g.page = *page;
            g.set_mode(mode);
            let size = Size::new(metrics::WINDOW_SIZE.0, metrics::SHEET_HEIGHT);
            let theme = g.theme.clone();
            let (frame, _) = canvas.draw(g.view(), size, scale, &theme);
            let name = if mode == Mode::Night { "night" } else { "day" };
            let path = dir.join(format!("{}-{name}@{scale}x.png", page.slug()));
            let file = std::io::BufWriter::new(std::fs::File::create(&path)?);
            let mut enc = png::Encoder::new(file, frame.size.width, frame.size.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()?.write_image_data(&frame.rgba)?;
            println!("saved {}", path.display());
        }
    }
    Ok(())
}

fn main() -> iced::Result {
    fonts::install();
    let mut args = std::env::args().skip_while(|a| a != "--title-bar-sheet");
    if args.next().is_some() {
        let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| "title-bar".into()));
        let scale = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
        if let Err(e) = sheet::run(&dir, scale) {
            eprintln!("title bar sheet: {e}");
        }
        return Ok(());
    }
    let mut args = std::env::args().skip_while(|a| a != "--onboarding-sheet");
    if args.next().is_some() {
        let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| "onboarding".into()));
        let scale = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
        if let Err(e) = sheet::onboarding(&dir, scale) {
            eprintln!("onboarding sheet: {e}");
        }
        return Ok(());
    }
    let mut args = std::env::args().skip_while(|a| a != "--ai-sheet");
    if args.next().is_some() {
        let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| "ai".into()));
        let scale = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
        if let Err(e) = sheet::ai(&dir, scale) {
            eprintln!("ai sheet: {e}");
        }
        return Ok(());
    }
    let mut args = std::env::args().skip_while(|a| a != "--thread-sheet");
    if args.next().is_some() {
        let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| "thread".into()));
        let scale = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
        if let Err(e) = sheet::thread(&dir, scale) {
            eprintln!("thread sheet: {e}");
        }
        return Ok(());
    }
    let mut args = std::env::args().skip_while(|a| a != "--page-sheet");
    if args.next().is_some() {
        let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| "pages".into()));
        let scale = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let slugs: Vec<String> = args.collect();
        if let Err(e) = page_sheet(&dir, scale, &slugs) {
            eprintln!("page sheet: {e}");
        }
        return Ok(());
    }
    let app = iced::application(Gallery::boot, Gallery::update, Gallery::view)
        .title("Tero · Design System")
        .theme(Gallery::theme)
        .default_font(fonts::UI)
        .window(window::Settings {
            size: Size::new(metrics::WINDOW_SIZE.0, metrics::WINDOW_SIZE.1),
            min_size: Some(Size::new(960.0, 640.0)),
            ..Default::default()
        })
        .antialiasing(true);
    app.run()
}

#[cfg(test)]
mod gaps {
    use super::*;

    /// Every page of the gallery, Night and Day: no two controls side by
    /// side (or one over the other) touch. Inside a component they keep
    /// at least the 2 px the grid allows there; a box that joins its
    /// children on purpose says so (`headless::JOINED`).
    #[test]
    fn no_controls_touch_on_any_page() {
        let mut canvas = tero_ui::headless::Canvas::new().expect("software renderer");
        let (mut g, _) = Gallery::boot();
        let mut found = Vec::new();
        for page in Page::ALL {
            for mode in [Mode::Night, Mode::Day] {
                g.page = *page;
                g.set_mode(mode);
                let size = Size::new(metrics::WINDOW_SIZE.0, metrics::SHEET_HEIGHT);
                let theme = g.theme.clone();
                let (_, report) = canvas.draw(g.view(), size, 1.0, &theme);
                for (a, b) in report.touching(tero_ui::tokens::form::MIN_GAP) {
                    found.push(format!("{}: {a:?} / {b:?}", page.slug()));
                }
            }
        }
        found.dedup();
        assert!(
            found.is_empty(),
            "{} touching:\n{}",
            found.len(),
            found.join("\n")
        );
    }

    /// Every list on every page lines up: one row height, the lead and
    /// title columns at one x down the list; cards of one width with
    /// even gutters.
    #[test]
    fn lists_line_up_on_every_page() {
        let mut canvas = tero_ui::headless::Canvas::new().expect("software renderer");
        let (mut g, _) = Gallery::boot();
        let mut found = Vec::new();
        for page in Page::ALL {
            g.page = *page;
            let size = Size::new(metrics::WINDOW_SIZE.0, metrics::SHEET_HEIGHT);
            let theme = g.theme.clone();
            let (_, report) = canvas.draw(g.view(), size, 1.0, &theme);
            found.extend(
                report
                    .misaligned()
                    .into_iter()
                    .map(|m| format!("{}: {m}", page.slug())),
            );
        }
        assert!(
            found.is_empty(),
            "{} misaligned:\n{}",
            found.len(),
            found.join("\n")
        );
    }
}

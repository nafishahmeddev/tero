//! Headless-friendly screenshot mode for design review.
use crate::{Mode, Page};
use iced::{Task, window};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum Message {
    Capture,
    Captured(window::Screenshot),
}

/// One capture: a page, a theme, and how far down the page it shows
/// (percent: 0 the top, 100 the end).
#[derive(Debug, Clone, Copy)]
pub struct Shot {
    pub page: Page,
    pub mode: Mode,
    pub at: u8,
}

/// `slug`, `slug:end` or `slug:<percent>`.
fn parse_target(o: &str) -> (&str, u8) {
    match o.rsplit_once(':') {
        Some((slug, "end")) => (slug, 100),
        Some((slug, n)) => match n.parse::<u8>() {
            Ok(n) => (slug, n.min(100)),
            Err(_) => (o, 0),
        },
        None => (o, 0),
    }
}

pub enum Next {
    Show(Shot),
    Task(Task<Message>),
    Exit,
}

pub struct Shooter {
    dir: PathBuf,
    queue: Vec<Shot>,
    index: usize,
}

impl Shooter {
    /// `--screenshot <dir> [page-slug[:end|:<percent>] ...]`
    pub fn from_args() -> Option<Self> {
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            if a == "--screenshot" {
                let dir = PathBuf::from(args.next().unwrap_or_else(|| "screenshots".into()));
                let only: Vec<String> = args.collect();
                let pages: Vec<(Page, u8)> = if only.is_empty() {
                    Page::ALL.iter().map(|p| (*p, 0)).collect()
                } else {
                    only.iter()
                        .filter_map(|o| {
                            let (slug, at) = parse_target(o);
                            Page::ALL
                                .iter()
                                .find(|p| p.slug() == slug)
                                .map(|p| (*p, at))
                        })
                        .collect()
                };
                let queue: Vec<Shot> = pages
                    .into_iter()
                    .flat_map(|(page, at)| {
                        [Mode::Night, Mode::Day].map(|mode| Shot { page, mode, at })
                    })
                    .collect();
                if queue.is_empty() {
                    let slugs: Vec<&str> = Page::ALL.iter().map(|p| p.slug()).collect();
                    eprintln!("no such page; pages are: {}", slugs.join(", "));
                    std::process::exit(2);
                }
                std::fs::create_dir_all(&dir).ok()?;
                return Some(Self {
                    dir,
                    queue,
                    index: 0,
                });
            }
        }
        None
    }

    pub fn current(&self) -> Shot {
        self.queue[self.index]
    }

    pub fn update(&mut self, msg: Message) -> Next {
        match msg {
            Message::Capture => Next::Task(
                window::latest()
                    .and_then(window::screenshot)
                    .map(Message::Captured),
            ),
            Message::Captured(image) => {
                let current = self.current();
                let name = format!(
                    "{}{}-{}.png",
                    current.page.slug(),
                    match current.at {
                        0 => String::new(),
                        100 => "-end".into(),
                        n => format!("-{n}"),
                    },
                    if current.mode == Mode::Night {
                        "night"
                    } else {
                        "day"
                    }
                );
                if let Err(e) = save_png(&self.dir.join(&name), &image) {
                    eprintln!("failed to save {name}: {e}");
                } else {
                    println!("saved {}", self.dir.join(&name).display());
                }
                self.index += 1;
                if self.index >= self.queue.len() {
                    Next::Exit
                } else {
                    Next::Show(self.current())
                }
            }
        }
    }
}

/// Give fonts and layout a moment, then capture.
pub fn start() -> Task<Message> {
    Task::perform(tokio::time::sleep(Duration::from_millis(1200)), |_| {
        Message::Capture
    })
}

pub fn settle() -> Task<Message> {
    Task::perform(tokio::time::sleep(Duration::from_millis(350)), |_| {
        Message::Capture
    })
}

fn save_png(
    path: &std::path::Path,
    shot: &window::Screenshot,
) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(file),
        shot.size.width,
        shot.size.height,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&shot.rgba)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_target;

    #[test]
    fn a_target_names_a_page_and_how_far_down() {
        assert_eq!(parse_target("icons"), ("icons", 0));
        assert_eq!(parse_target("icons:end"), ("icons", 100));
        assert_eq!(parse_target("terminal:60"), ("terminal", 60));
        assert_eq!(parse_target("terminal:250"), ("terminal", 100));
        assert_eq!(parse_target("odd:name"), ("odd:name", 0));
    }
}

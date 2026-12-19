//! `--title-bar-sheet <dir> [scale]`: the title bar with 0 to 50 tabs at
//! each window width, Night and Day, drawn off screen into one PNG per
//! width and theme.
use crate::pages::title_bar::{self, COUNTS};
use iced::Size;
use iced::widget::{column, container};
use std::path::Path;
use tero_ui::components::StripView;
use tero_ui::headless::Canvas;
use tero_ui::{Element, Theme, tokens};

const WIDTHS: [f32; 4] = [800.0, 1100.0, 1440.0, 1920.0];

pub fn run(dir: &Path, scale: f32) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let mut canvas = Canvas::new().ok_or("no software renderer")?;
    let gap = tokens::space::SM;
    for (name, dark) in [("night", true), ("day", false)] {
        let theme = Theme::new(dark);
        for width in WIDTHS {
            let rows = COUNTS.iter().map(|&n| {
                container(title_bar::bar(n, StripView::default(), ()))
                    .height(tokens::layout::CHROME_HEIGHT)
                    .into()
            });
            let sheet: Element<'_, ()> = column(rows).spacing(gap).into();
            let height = COUNTS.len() as f32 * (tokens::layout::CHROME_HEIGHT + gap) - gap;
            let (frame, report) = canvas.draw(sheet, Size::new(width, height), scale, &theme);
            if !report.spills.is_empty() {
                eprintln!("{name} {width}: spills {:?}", report.spills);
            }
            let path = dir.join(format!("title-bar-{width}-{name}.png"));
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

/// `--onboarding-sheet <dir> [scale]`: every first-run step in each of
/// its states as a whole window, at the start size and the smallest the
/// window allows, Night and Day.
pub fn onboarding(dir: &Path, scale: f32) -> Result<(), Box<dyn std::error::Error>> {
    use tero_ui::components::firstrun;
    std::fs::create_dir_all(dir)?;
    let mut canvas = Canvas::new().ok_or("no software renderer")?;
    let sizes = [
        Size::new(1440.0, 900.0),
        Size::new(
            tokens::layout::MIN_WINDOW_WIDTH,
            tokens::layout::MIN_WINDOW_HEIGHT,
        ),
    ];
    for (name, dark) in [("night", true), ("day", false)] {
        let theme = Theme::new(dark);
        for size in sizes {
            for (step, card) in crate::pages::onboarding::steps(&theme) {
                let screen = firstrun::screen(iced::widget::space(), card);
                let (shot, report) = canvas.draw(screen, size, scale, &theme);
                if !report.spills.is_empty() {
                    eprintln!("{step} {name} {}: spills {:?}", size.width, report.spills);
                }
                let path = dir.join(format!("{step}-{name}-{}.png", size.width));
                let file = std::io::BufWriter::new(std::fs::File::create(&path)?);
                let mut enc = png::Encoder::new(file, shot.size.width, shot.size.height);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header()?.write_image_data(&shot.rgba)?;
            }
        }
    }
    println!("saved to {}", dir.display());
    Ok(())
}

/// `--ai-sheet <dir> [scale]`: AI's whole windows on mock data, at
/// the start size and the smallest the window allows, Night and Day.
pub fn ai(dir: &Path, scale: f32) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let mut canvas = Canvas::new().ok_or("no software renderer")?;
    let sizes = [
        Size::new(1440.0, 900.0),
        Size::new(
            tokens::layout::MIN_WINDOW_WIDTH,
            tokens::layout::MIN_WINDOW_HEIGHT,
        ),
    ];
    for (name, dark) in [("night", true), ("day", false)] {
        let theme = Theme::new(dark);
        for size in sizes {
            for (shot, window) in crate::pages::ai_inline::windows(&theme) {
                let (frame, report) = canvas.draw(window, size, scale, &theme);
                if !report.spills.is_empty() {
                    eprintln!("{shot} {name} {}: spills {:?}", size.width, report.spills);
                }
                let path = dir.join(format!("{shot}-{name}-{}.png", size.width));
                let file = std::io::BufWriter::new(std::fs::File::create(&path)?);
                let mut enc = png::Encoder::new(file, frame.size.width, frame.size.height);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header()?.write_image_data(&frame.rgba)?;
            }
        }
    }
    println!("saved to {}", dir.display());
    Ok(())
}

/// `--thread-sheet <dir> [scale]`: the conversation in the terminal, in
/// Night, Day and a few schemes.
pub fn thread(dir: &Path, scale: f32) -> Result<(), Box<dyn std::error::Error>> {
    use tero_ui::theme::schemes;
    std::fs::create_dir_all(dir)?;
    let mut canvas = Canvas::new().ok_or("no software renderer")?;
    let size = Size::new(1200.0, 760.0);
    let app = Theme::night();
    let mut looks = vec![("night", Theme::night()), ("day", Theme::day())];
    for id in ["dracula", "solarized-light", "gruvbox-dark", "github-light"] {
        if let Some(s) = schemes::find(id) {
            looks.push((id, app.for_session(&s.colors)));
        }
    }
    for (name, theme) in looks {
        for (shot, window) in crate::pages::ai_thread::windows(&theme) {
            let (frame, report) = canvas.draw(window, size, scale, &theme);
            if !report.spills.is_empty() {
                eprintln!("{shot} {name}: spills {:?}", report.spills);
            }
            let path = dir.join(format!("{shot}-{name}.png"));
            let file = std::io::BufWriter::new(std::fs::File::create(&path)?);
            let mut enc = png::Encoder::new(file, frame.size.width, frame.size.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()?.write_image_data(&frame.rgba)?;
        }
    }
    println!("saved to {}", dir.display());
    Ok(())
}

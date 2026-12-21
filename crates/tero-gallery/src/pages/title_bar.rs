//! The title bar with any number of tabs: what it looks like with none,
//! one, a few and very many, and (`--title-bar-sheet`) at every window
//! width, Night and Day.
use crate::Message;
use iced::widget::{column, container, row, space};
use std::rc::Rc;
use tero_ui::components::{
    ChromeBar, ChromeTab, Strip, StripView, chrome_toggle, chrome_toggle_noted, typography,
};
use tero_ui::{Element, Glyph, Icon, OsMark, tokens};

/// The tab counts shown.
pub const COUNTS: [usize; 6] = [0, 1, 3, 8, 20, 50];

/// Titles as sessions have them: short host names, and some long ones.
fn title(i: usize) -> String {
    const NAMES: [&str; 6] = [
        "api-prod-01",
        "postgres-primary",
        "deploy@build-runner-eu-central-1.internal",
        "staging-web",
        "Local Terminal",
        "bastion",
    ];
    NAMES[i % NAMES.len()].to_owned()
}

fn glyph(i: usize) -> Glyph {
    match i % 4 {
        0 => Glyph::Os(OsMark::Ubuntu),
        1 => Glyph::Os(OsMark::Debian),
        2 => Glyph::Plain(Icon::Host),
        _ => Glyph::Icon(Icon::Terminal),
    }
}

/// The app's title bar with `count` session tabs, the first in front.
/// `view` is where the strip is scrolled (the fades follow it).
pub fn bar<M: Clone + 'static>(count: usize, view: StripView, noop: M) -> Element<'static, M> {
    noted_bar(count, view, noop, false)
}

/// [`bar`], with the Settings gear `noted` while a newer Tero is out.
fn noted_bar<M: Clone + 'static>(
    count: usize,
    view: StripView,
    noop: M,
    noted: bool,
) -> Element<'static, M> {
    let m = noop.clone();
    // The safe tab names the safe in use; its caret lists every safe.
    let safe = ChromeTab::new("Personal", noop.clone())
        .icon(Icon::Safe)
        .active(count == 0)
        .menu(move |_| m.clone(), false)
        .view(None);
    let sftp = ChromeTab::new("SFTP", noop.clone())
        .icon(Icon::Files)
        .view(None);
    let n = noop.clone();
    ChromeBar {
        lead: space().width(tokens::layout::TRAFFIC_LIGHTS_WIDTH).into(),
        fixed: vec![safe, sftp],
        tabs: (0..count)
            .map(|i| {
                ChromeTab::new(title(i), noop.clone())
                    .icon(glyph(i))
                    .session()
                    .active(i == 0)
                    .on_close(noop.clone())
            })
            .collect(),
        decorate: Box::new(|_, item| item),
        new_tab: noop.clone(),
        filler: Box::new(|free| free),
        trailing: Some(
            row![
                chrome_toggle(Icon::SidePanel, "Side panel", false, noop.clone()),
                chrome_toggle_noted(Icon::Settings, "Settings", false, noted, noop.clone()),
            ]
            .spacing(tokens::space::XS)
            .into(),
        ),
        on_drag: noop.clone(),
        on_zoom: noop.clone(),
        strip: Strip {
            id: format!("title-bar-{count}").into(),
            view,
            on_scroll: Rc::new(move |_| n.clone()),
        },
        on_list: {
            let n = noop.clone();
            Rc::new(move |_| n.clone())
        },
    }
    .into()
}

pub fn page() -> Element<'static, Message> {
    let mut list = column![].spacing(tokens::space::LG);
    for count in COUNTS {
        let label = match count {
            0 => "No sessions".to_owned(),
            1 => "1 tab".to_owned(),
            n => format!("{n} tabs"),
        };
        list = list.push(
            column![
                typography::label(label),
                container(bar(count, StripView::default(), Message::Noop))
                    .height(tokens::layout::CHROME_HEIGHT),
            ]
            .spacing(tokens::space::SM),
        );
    }
    list.push(
        column![
            typography::label("A newer Tero is out"),
            container(noted_bar(2, StripView::default(), Message::Noop, true))
                .height(tokens::layout::CHROME_HEIGHT),
        ]
        .spacing(tokens::space::SM),
    )
    .into()
}

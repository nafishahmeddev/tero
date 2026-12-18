//! The title bar holds any number of tabs at any window width: the right
//! group stays pinned and whole, tabs never run under it, few tabs sit at
//! their own width with + right after them, and many scroll.
use iced::widget::{container, row, space};
use iced::{Rectangle, Size};
use std::rc::Rc;
use tero_ui::components::{ChromeBar, ChromeTab, Strip, StripView, chrome_icon};
use tero_ui::headless::{Canvas, Report};
use tero_ui::{Element, Icon, Theme, tokens};

const COUNTS: [usize; 6] = [0, 1, 3, 8, 20, 50];
const WIDTHS: [f32; 4] = [800.0, 1100.0, 1440.0, 1920.0];

fn title(i: usize) -> String {
    if i.is_multiple_of(3) {
        format!("deploy@very-long-host-name-{i}.eu-central.example.internal")
    } else {
        format!("host-{i}")
    }
}

fn bar(count: usize) -> Element<'static, ()> {
    let fixed = |id: &'static str| -> Element<'static, ()> {
        container(space().width(tokens::layout::CHROME_TAB_HEIGHT * 2.0))
            .id(id)
            .into()
    };
    ChromeBar {
        lead: space().width(tokens::layout::TRAFFIC_LIGHTS_WIDTH).into(),
        fixed: vec![fixed("safe"), fixed("sftp")],
        tabs: (0..count)
            .map(|i| {
                ChromeTab::new(title(i), ())
                    .session()
                    .active(i == 0)
                    .on_close(())
            })
            .collect(),
        decorate: Box::new(|i, item| container(item).id(format!("tab-{i}")).into()),
        new_tab: (),
        filler: Box::new(|free| free),
        trailing: Some(
            container(row![
                chrome_icon(Icon::SidePanel, "Side panel", ()),
                chrome_icon(Icon::Settings, "Settings", ())
            ])
            .id("trailing")
            .into(),
        ),
        on_drag: (),
        on_zoom: (),
        strip: Strip {
            id: "strip".into(),
            view: StripView::default(),
            on_scroll: Rc::new(|_| ()),
        },
        on_list: Rc::new(|_| ()),
    }
    .into()
}

fn draw(count: usize, width: f32) -> Report {
    let mut canvas = Canvas::new().expect("software renderer");
    let size = Size::new(width, tokens::layout::CHROME_HEIGHT);
    canvas.draw(bar(count), size, 1.0, &Theme::new(true)).1
}

fn overlaps(a: Rectangle, b: Rectangle) -> bool {
    a.x < b.x + b.width - 0.5 && b.x < a.x + a.width - 0.5
}

#[test]
fn the_right_group_is_never_covered_or_pushed_out() {
    let trailing_width = 2.0 * tokens::layout::CHROME_TAB_HEIGHT;
    for width in WIDTHS {
        for count in COUNTS {
            let r = draw(count, width);
            let at = format!("{count} tabs at {width}");
            assert!(r.spills.is_empty(), "{at}: spills {:?}", r.spills);
            let trailing = r.bounds("trailing").expect("trailing laid out");
            assert!(
                (trailing.width - trailing_width).abs() < 0.5,
                "{at}: squeezed"
            );
            assert!(
                trailing.x + trailing.width <= width - tokens::inset::CHROME_X + 0.5,
                "{at}: pushed past the edge"
            );
            for fixed in ["safe", "sftp"] {
                let b = r.bounds(fixed).unwrap();
                assert!(
                    !overlaps(b, trailing),
                    "{at}: {fixed} under the right group"
                );
            }
            // Tabs either sit in the open, clear of the right group, or in
            // the scrolling strip, which itself stays clear of it.
            match r.scrolls.first() {
                Some(strip) => assert!(!overlaps(strip.bounds, trailing), "{at}: strip under it"),
                None => {
                    for i in 0..count {
                        let tab = r.bounds(format!("tab-{i}")).unwrap();
                        assert!(!overlaps(tab, trailing), "{at}: tab {i} under it");
                    }
                }
            }
        }
    }
}

#[test]
fn few_tabs_keep_their_width_and_sit_side_by_side() {
    let r = draw(3, 1920.0);
    assert!(r.scrolls.is_empty());
    let tabs: Vec<Rectangle> = (0..3)
        .map(|i| r.bounds(format!("tab-{i}")).unwrap())
        .collect();
    for pair in tabs.windows(2) {
        let gap = pair[1].x - (pair[0].x + pair[0].width);
        assert!((gap - tokens::space::XS).abs() < 0.5, "gap {gap}");
    }
    assert!(tabs[0].width > tokens::layout::CHROME_TAB_SQUEEZE);
}

#[test]
fn many_tabs_scroll_at_the_squeeze_width() {
    for width in WIDTHS {
        let r = draw(50, width);
        let strip = r.scrolls.first().expect("the strip scrolls");
        assert!(strip.content.width > strip.bounds.width);
        let tab = r.bounds("tab-1").unwrap();
        assert!((tab.width - tokens::layout::CHROME_TAB_SQUEEZE).abs() < 0.5);
    }
}

/// What the hit test bar sends.
#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Select(usize),
    Close(usize),
    NewTab,
    Drag,
    Zoom,
    Other,
}

fn hit_bar(count: usize) -> Element<'static, Hit> {
    ChromeBar {
        lead: space().width(tokens::layout::TRAFFIC_LIGHTS_WIDTH).into(),
        fixed: vec![],
        tabs: (0..count)
            .map(|i| {
                ChromeTab::new(title(i), Hit::Select(i))
                    .session()
                    .on_close(Hit::Close(i))
            })
            .collect(),
        decorate: Box::new(|i, item| container(item).id(format!("tab-{i}")).into()),
        new_tab: Hit::NewTab,
        filler: Box::new(|free| free),
        trailing: Some(
            container(chrome_icon(Icon::Settings, "Settings", Hit::Other))
                .id("trailing")
                .into(),
        ),
        on_drag: Hit::Drag,
        on_zoom: Hit::Zoom,
        strip: Strip {
            id: "strip".into(),
            view: StripView::default(),
            on_scroll: Rc::new(|_| Hit::Other),
        },
        on_list: Rc::new(|_| Hit::Other),
    }
    .into()
}

/// A press on a tab is the tab's: it never moves the window, so the tab
/// can be picked up. A press on the bar's empty space moves the window.
#[test]
fn a_press_on_a_tab_selects_it_and_only_empty_space_moves_the_window() {
    let size = Size::new(1200.0, tokens::layout::CHROME_HEIGHT);
    let mut canvas = Canvas::new().expect("software renderer");
    let r = canvas.draw(hit_bar(3), size, 1.0, &Theme::new(true)).1;
    for i in 0..3 {
        let tab = r.bounds(format!("tab-{i}")).unwrap();
        // Right of the leading close slot: the tab's label.
        let at = iced::Point::new(tab.x + tab.width * 0.6, tab.center_y());
        let sent = canvas.click(hit_bar(3), size, at);
        assert_eq!(sent, vec![Hit::Select(i)], "tab {i}");
    }
    let last = r.bounds("tab-2").unwrap();
    let trailing = r.bounds("trailing").unwrap();
    // Well past + and clear of the right group: free space.
    let free = iced::Point::new(
        (last.x + last.width + trailing.x) / 2.0 + 40.0,
        last.center_y(),
    );
    assert_eq!(canvas.click(hit_bar(3), size, free), vec![Hit::Drag]);
    // The traffic lights' room drags too.
    let lights = iced::Point::new(tokens::layout::TRAFFIC_LIGHTS_WIDTH / 2.0, last.center_y());
    assert_eq!(canvas.click(hit_bar(3), size, lights), vec![Hit::Drag]);
}

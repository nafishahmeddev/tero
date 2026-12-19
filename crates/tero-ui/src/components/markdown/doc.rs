//! Markdown into blocks, whole or while it is still arriving.
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// A piece of text in one style.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub strong: bool,
    pub emphasis: bool,
    pub struck: bool,
    pub code: bool,
    /// The address it links to.
    pub link: Option<String>,
    /// How long ago it came, while it is still fading in.
    pub age: Option<f32>,
    /// The caret after the newest text.
    pub caret: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Run>),
    Paragraph(Vec<Run>),
    Code {
        language: String,
        text: String,
    },
    List {
        /// The first number; none for bullets.
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Quote(Vec<Block>),
    Table {
        align: Vec<Align>,
        head: Vec<Vec<Run>>,
        rows: Vec<Vec<Vec<Run>>>,
    },
    Rule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// A whole answer.
pub fn parse(text: &str) -> Vec<Block> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let mut events = Parser::new_ext(text, options);
    blocks(&mut events, None)
}

/// An answer that is still arriving: what can't be told yet is held back
/// or closed, so nothing shown changes its kind when more comes.
pub fn parse_partial(text: &str) -> Vec<Block> {
    parse(&settled(text))
}

/// The words `text` begins with, without its marks: the first heading or
/// paragraph.
pub fn first_words(text: &str) -> String {
    parse(text)
        .into_iter()
        .find_map(|b| match b {
            Block::Heading(_, runs) | Block::Paragraph(runs) => {
                let words: String = runs.into_iter().map(|r| r.text).collect();
                Some(words.split_whitespace().collect::<Vec<_>>().join(" "))
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// Blocks up to the end of `until`.
fn blocks(events: &mut Parser<'_>, until: Option<TagEnd>) -> Vec<Block> {
    let mut out = vec![];
    // Text straight in a tight list's item, which has no paragraph.
    let mut loose: Vec<Run> = vec![];
    let mut style = Run::default();
    while let Some(event) = events.next() {
        match event {
            Event::End(end) if Some(end) == until => break,
            Event::Start(tag) if is_block(&tag) => {
                flush(&mut loose, &mut out);
                block(events, tag, &mut out);
            }
            Event::Rule => {
                flush(&mut loose, &mut out);
                out.push(Block::Rule);
            }
            other => inline(other, &mut style, &mut loose),
        }
    }
    flush(&mut loose, &mut out);
    out
}

fn is_block(tag: &Tag<'_>) -> bool {
    !matches!(
        tag,
        Tag::Strong | Tag::Emphasis | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }
    )
}

fn flush(loose: &mut Vec<Run>, out: &mut Vec<Block>) {
    if !loose.is_empty() {
        out.push(Block::Paragraph(std::mem::take(loose)));
    }
}

fn block(events: &mut Parser<'_>, tag: Tag<'_>, out: &mut Vec<Block>) {
    let end = tag.to_end();
    match tag {
        Tag::Heading { level, .. } => {
            let level = match level {
                HeadingLevel::H1 => 1,
                HeadingLevel::H2 => 2,
                _ => 3,
            };
            out.push(Block::Heading(level, runs(events, end)));
        }
        Tag::Paragraph => out.push(Block::Paragraph(runs(events, end))),
        Tag::CodeBlock(kind) => {
            let language = match kind {
                // "bash title=x": only the first word names the language.
                CodeBlockKind::Fenced(info) => info
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_lowercase(),
                CodeBlockKind::Indented => String::new(),
            };
            let mut text = String::new();
            for event in events.by_ref() {
                match event {
                    Event::End(e) if e == end => break,
                    Event::Text(t) => text.push_str(&t),
                    _ => {}
                }
            }
            text.truncate(text.trim_end().len());
            out.push(Block::Code { language, text });
        }
        Tag::List(start) => {
            let mut items = vec![];
            while let Some(event) = events.next() {
                match event {
                    Event::End(e) if e == end => break,
                    Event::Start(Tag::Item) => items.push(blocks(events, Some(TagEnd::Item))),
                    _ => {}
                }
            }
            out.push(Block::List { start, items });
        }
        Tag::BlockQuote(_) => out.push(Block::Quote(blocks(events, Some(end)))),
        Tag::Table(align) => {
            let align = align
                .into_iter()
                .map(|a| match a {
                    Alignment::Center => Align::Center,
                    Alignment::Right => Align::Right,
                    Alignment::Left | Alignment::None => Align::Left,
                })
                .collect();
            let (mut head, mut rows, mut row) = (vec![], vec![], vec![]);
            while let Some(event) = events.next() {
                match event {
                    Event::End(TagEnd::Table) => break,
                    Event::End(TagEnd::TableHead) => head = std::mem::take(&mut row),
                    Event::End(TagEnd::TableRow) => rows.push(std::mem::take(&mut row)),
                    Event::Start(Tag::TableCell) => row.push(runs(events, TagEnd::TableCell)),
                    _ => {}
                }
            }
            out.push(Block::Table { align, head, rows });
        }
        // Nothing else is asked of the parser; its text still shows.
        _ => out.extend(blocks(events, Some(end))),
    }
}

fn runs(events: &mut Parser<'_>, end: TagEnd) -> Vec<Run> {
    let mut out = vec![];
    let mut style = Run::default();
    for event in events.by_ref() {
        if matches!(&event, Event::End(e) if *e == end) {
            break;
        }
        inline(event, &mut style, &mut out);
    }
    out
}

fn inline(event: Event<'_>, style: &mut Run, out: &mut Vec<Run>) {
    let mut push = |text: &str, code: bool, style: &Run| {
        let run = Run {
            text: text.to_owned(),
            code,
            ..style.clone()
        };
        match out.last_mut() {
            Some(last)
                if !code
                    && Run {
                        text: String::new(),
                        ..last.clone()
                    } == *style =>
            {
                last.text.push_str(text);
            }
            _ => out.push(run),
        }
    };
    match event {
        Event::Start(Tag::Strong) => style.strong = true,
        Event::End(TagEnd::Strong) => style.strong = false,
        Event::Start(Tag::Emphasis) => style.emphasis = true,
        Event::End(TagEnd::Emphasis) => style.emphasis = false,
        Event::Start(Tag::Strikethrough) => style.struck = true,
        Event::End(TagEnd::Strikethrough) => style.struck = false,
        Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
            style.link = Some(dest_url.into_string());
        }
        Event::End(TagEnd::Link | TagEnd::Image) => style.link = None,
        Event::Code(t) => push(&t, true, style),
        // HTML is text here: it is shown, never acted on.
        Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => push(&t, false, style),
        Event::SoftBreak => push(" ", false, style),
        Event::HardBreak => push("\n", false, style),
        _ => {}
    }
}

/// `text` without what can't be told yet: a line of markers with no
/// words, a table before its second line, half a table row; and with an
/// open span closed.
fn settled(text: &str) -> String {
    let start = text.rfind('\n').map_or(0, |i| i + 1);
    let last = &text[start..];
    let fence = |l: &str| {
        let l = l.trim_start();
        l.starts_with("```") || l.starts_with("~~~")
    };
    let open = text[..start].lines().filter(|l| fence(l)).count() % 2 == 1;
    if open {
        // In code: only a closing fence that is still being typed waits.
        let closing = !last.trim().is_empty() && last.trim().chars().all(|c| c == '`' || c == '~');
        return if closing && last.trim().len() < 3 {
            text[..start].to_owned()
        } else {
            text.to_owned()
        };
    }
    // A fence's language is still being typed.
    if fence(last) {
        return text[..start].to_owned();
    }
    // The lines of the last paragraph that look like a table.
    let para = text.rfind("\n\n").map_or(0, |i| i + 2);
    let body = &text[para..];
    if let Some(at) = body
        .split_inclusive('\n')
        .scan(0, |at, l| {
            let from = *at;
            *at += l.len();
            Some((from, l))
        })
        .find(|(_, l)| l.trim_start().starts_with('|'))
        .map(|(at, _)| at)
    {
        let mut rows = body[at..].split_inclusive('\n').skip(1);
        let ruled = rows.next().is_some_and(|l| {
            l.ends_with('\n') && l.contains('-') && l.trim().chars().all(|c| "|-: ".contains(c))
        });
        return if ruled {
            text[..start].to_owned()
        } else {
            text[..para + at].to_owned()
        };
    }
    // Markers with no words yet: "#", "-", "2.", "**", "---".
    let words = last.trim().trim_start_matches(|c: char| c.is_ascii_digit());
    if !last.trim().is_empty() && words.chars().all(|c| "#*-+>_`~.)=".contains(c)) {
        return text[..start].to_owned();
    }
    format!("{}{}", &text[..start], closed(last))
}

/// `line` with its open spans closed, and a half-typed link as its words.
fn closed(line: &str) -> String {
    let mut line = line.trim_end_matches(['*', '_', '~', '`']).to_owned();
    if line.matches('`').count() % 2 == 1 {
        line.push('`');
        return line;
    }
    if let Some(i) = line.rfind('[')
        && !line[i..].contains(')')
        && line[..i].matches('`').count().is_multiple_of(2)
    {
        let words = line[i + 1..]
            .split(']')
            .next()
            .unwrap_or_default()
            .to_owned();
        line.truncate(i);
        line.push_str(&words);
    }
    let prose: String = line.split('`').step_by(2).collect();
    let pairs = prose.matches("**").count();
    let singles = prose
        .replace("**", "")
        .trim_start()
        .trim_start_matches("* ")
        .matches('*')
        .count();
    if singles % 2 == 1 {
        line.push('*');
    }
    if pairs % 2 == 1 {
        line.push_str("**");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_words_come_without_their_marks() {
        let said = "Port **8080** is taken by `node`.\n\nStop it.";
        assert_eq!(first_words(said), "Port 8080 is taken by node.");
        assert_eq!(first_words("# What to do\n\n1. Wait"), "What to do");
        assert_eq!(first_words("```sh\nls\n```"), "");
    }

    fn plain(text: &str) -> Run {
        Run {
            text: text.into(),
            ..Run::default()
        }
    }

    /// Every construct an answer uses.
    const CORPUS: &str = "# Disk is full\n\nThe **root** disk is at *95%*, see `df -h`.\n\n## What to do\n\n1. Look\n   - nested\n   - twice\n2. Remove\n\n```bash\ndu -sh /var/* | sort -h\n```\n\n| Path | Size |\n| --- | ---: |\n| /var/log | 31G |\n| /var/lib | 12G |\n\n> Back it up first.\n\n---\n\nSee [the manual](https://example.com/du), ~~or not~~.\n";

    #[test]
    fn every_kind_of_block_is_read() {
        let b = parse(CORPUS);
        assert!(matches!(&b[0], Block::Heading(1, r) if r == &[plain("Disk is full")]));
        let Block::Paragraph(r) = &b[1] else { panic!() };
        assert!(r.iter().any(|r| r.strong && r.text == "root"));
        assert!(r.iter().any(|r| r.emphasis && r.text == "95%"));
        assert!(r.iter().any(|r| r.code && r.text == "df -h"));
        assert!(matches!(&b[2], Block::Heading(2, _)));
        let Block::List { start, items } = &b[3] else {
            panic!()
        };
        assert_eq!((*start, items.len()), (Some(1), 2));
        assert!(matches!(&items[0][1], Block::List { start: None, items } if items.len() == 2));
        assert_eq!(
            b[4],
            Block::Code {
                language: "bash".into(),
                text: "du -sh /var/* | sort -h".into()
            }
        );
        let Block::Table { align, head, rows } = &b[5] else {
            panic!()
        };
        assert_eq!(align, &[Align::Left, Align::Right]);
        assert_eq!((head.len(), rows.len()), (2, 2));
        assert_eq!(rows[1][1], [plain("12G")]);
        assert!(matches!(&b[6], Block::Quote(q) if q.len() == 1));
        assert_eq!(b[7], Block::Rule);
        let Block::Paragraph(r) = &b[8] else { panic!() };
        assert!(
            r.iter()
                .any(|r| r.link.as_deref() == Some("https://example.com/du"))
        );
        assert!(r.iter().any(|r| r.struck));
    }

    #[test]
    fn html_is_text() {
        let b = parse("Use <b>this</b>.");
        assert!(matches!(&b[0], Block::Paragraph(r) if r == &[plain("Use <b>this</b>.")]));
    }

    fn kinds(b: &[Block]) -> Vec<std::mem::Discriminant<Block>> {
        b.iter().map(std::mem::discriminant).collect()
    }

    /// At every letter of the corpus, each block already shown keeps its
    /// kind and its place in all that follows: nothing flickers.
    #[test]
    fn what_is_shown_never_changes_its_kind() {
        let mut shown = vec![];
        for (i, _) in CORPUS.char_indices().skip(1) {
            let now = kinds(&parse_partial(&CORPUS[..i]));
            assert!(
                now.len() >= shown.len() && now[..shown.len()] == shown[..],
                "after {:?}",
                &CORPUS[i.saturating_sub(24)..i]
            );
            shown = now;
        }
        assert_eq!(shown, kinds(&parse(CORPUS))[..shown.len()]);
    }

    /// Nor does a marker show before what it marks is known.
    #[test]
    fn no_marker_shows_while_it_is_typed() {
        fn check(b: &[Block]) {
            let clean = |r: &[Run]| {
                for r in r.iter().filter(|r| !r.code) {
                    assert!(!r.text.contains(['`', '*', '[', '|', '~']), "{:?}", r.text);
                }
            };
            for b in b {
                match b {
                    Block::Heading(_, r) | Block::Paragraph(r) => clean(r),
                    Block::List { items, .. } => items.iter().for_each(|i| check(i)),
                    Block::Quote(q) => check(q),
                    Block::Table { head, rows, .. } => {
                        head.iter()
                            .chain(rows.iter().flatten())
                            .for_each(|c| clean(c));
                    }
                    Block::Code { .. } | Block::Rule => {}
                }
            }
        }
        let text = CORPUS.replace("~~or not~~", "or not");
        for (i, _) in text.char_indices() {
            check(&parse_partial(&text[..i]));
        }
    }

    #[test]
    fn code_shows_as_it_comes() {
        let b = parse_partial("```sh\nls -l\ndf");
        assert!(matches!(&b[0], Block::Code { text, .. } if text == "ls -l\ndf"));
    }
}

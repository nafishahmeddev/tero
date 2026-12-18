//! Tags as chips, each with its own remove, and a field that adds the
//! next one on Return or a comma.
use crate::style::{container::Class, text_input};
use crate::{Element, Tone, tokens};
use iced::widget::{container, row, text_input as input};
use iced::{Length, alignment};

/// `tone_of` colours each chip the way tags are coloured elsewhere.
pub fn tag_input<'a, M: Clone + 'a>(
    tags: &'a [String],
    draft: &'a str,
    tone_of: impl Fn(&str) -> Tone,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: M,
    on_remove: impl Fn(usize) -> M,
) -> Element<'a, M> {
    let mut chips = row![]
        .spacing(tokens::space::XS)
        .align_y(alignment::Vertical::Center);
    for (i, t) in tags.iter().enumerate() {
        chips = chips.push(super::chip(t.as_str(), tone_of(t), on_remove(i)));
    }
    let field = input(if tags.is_empty() { "Add a tag" } else { "" }, draft)
        .on_input(on_input)
        .on_submit(on_submit)
        .size(tokens::text::BODY)
        .padding(tokens::inset::FIELD)
        .width(tokens::field::TAG_DRAFT)
        .class(text_input::Class::Bare);
    container(
        row![chips, field]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center)
            .wrap(),
    )
    .padding(tokens::inset::TAGS)
    .width(Length::Fill)
    .class(Class::Field { focused: false })
    .into()
}

/// Splits what was typed into tags: commas end a tag, blanks are dropped,
/// and a tag already present is not added twice.
pub fn add_tags(tags: &mut Vec<String>, typed: &str) {
    for t in typed.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !tags.iter().any(|x| x.eq_ignore_ascii_case(t)) {
            tags.push(t.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::add_tags;

    #[test]
    fn commas_split_blanks_and_repeats_drop() {
        let mut tags = vec!["prod".to_string()];
        add_tags(&mut tags, " api, ,Prod,db ");
        assert_eq!(tags, ["prod", "api", "db"]);
    }
}

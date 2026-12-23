//! Shows text with headings, lists and pictures, such as the description of a mod.

use crate::{
    backend::{Block, BlockKind, Run},
    theme,
    view::picture,
};
use havasu_ui::{
    gpui::{
        AnyElement, FontStyle, FontWeight, HighlightStyle, Hsla, InteractiveText,
        StrikethroughStyle, StyledText, UnderlineStyle,
    },
    prelude::*,
};
use std::rc::Rc;

pub(crate) type LinkHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// The elements for some text that is `width` points wide.
pub(crate) fn rich_text(
    id: &str,
    blocks: &[Block],
    width: f32,
    on_link: &LinkHandler,
) -> Vec<AnyElement> {
    blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            let id = SharedString::from(format!("{id}/{index}"));
            let text = || {
                styled(
                    id.clone(),
                    &block.runs,
                    block.kind == BlockKind::Code,
                    on_link,
                )
            };
            let place = div()
                .w_full()
                .when(block.center, |place| place.text_center());
            match block.kind {
                BlockKind::Text => place.pb(px(9.)).child(text()).into_any_element(),
                BlockKind::Heading => {
                    let size = match block.level {
                        1 => 20.,
                        2 => 17.,
                        3 => 15.,
                        _ => 13.5,
                    };
                    place
                        .when(index > 0, |place| place.pt(px(9.)))
                        .pb(px(6.))
                        .text_size(px(size))
                        .line_height(px((size * 1.3).round()))
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::text())
                        .child(text())
                        .into_any_element()
                }
                BlockKind::Item => {
                    let indent = 18. * block.level.saturating_sub(1).min(5) as f32;
                    let is_last = blocks
                        .get(index + 1)
                        .is_none_or(|next| next.kind != BlockKind::Item);
                    div()
                        .flex()
                        .w_full()
                        .pl(px(indent))
                        .pb(px(if is_last { 9. } else { 4. }))
                        .child(
                            div()
                                .flex_none()
                                .min_w(px(18.))
                                .pr(px(6.))
                                .text_color(theme::secondary_text())
                                .child(block.marker.clone()),
                        )
                        .child(div().flex_1().min_w_0().child(text()))
                        .into_any_element()
                }
                BlockKind::Code => div()
                    .w_full()
                    .px(px(12.))
                    // Lines of the same code are separate blocks.
                    .py(px(1.))
                    .bg(theme::card())
                    .font_family(crate::form::monospace())
                    .text_size(px(11.5))
                    .child(text())
                    .into_any_element(),
                BlockKind::Rule => div()
                    .w_full()
                    .h(px(1.))
                    .my(px(9.))
                    .bg(theme::card_line())
                    .into_any_element(),
                BlockKind::Images => div()
                    .flex()
                    .flex_wrap()
                    .w_full()
                    .gap(px(6.))
                    .pb(px(9.))
                    .when(block.center, |row| row.justify_center())
                    .children(block.images.iter().enumerate().map(|(number, image)| {
                        let ratio = image.height.max(1.) / image.width.max(1.);
                        let wanted = if image.shown_width > 0. {
                            image.shown_width
                        } else if image.shown_height > 0. {
                            image.shown_height / ratio
                        } else {
                            image.width
                        };
                        let shown = wanted.clamp(1., width);
                        div()
                            .id((id.clone(), number))
                            .flex_none()
                            .rounded(px(6.))
                            .overflow_hidden()
                            .child(picture(&image.path, px(shown), px(shown * ratio)))
                            .when(!image.link.is_empty(), |frame| {
                                let (link, on_link) = (image.link.clone(), on_link.clone());
                                frame.cursor_pointer().on_click(move |_, window, cx| {
                                    on_link(&link, window, cx);
                                })
                            })
                    }))
                    .into_any_element(),
            }
        })
        .collect()
}

fn styled(
    id: SharedString,
    runs: &[Run],
    is_block: bool,
    on_link: &LinkHandler,
) -> InteractiveText {
    let mut text = String::new();
    let mut highlights = Vec::new();
    let mut ranges = Vec::new();
    let mut links = Vec::new();
    for run in runs {
        let start = text.len();
        text.push_str(&run.text);
        let range = start..text.len();
        let is_link = !run.link.is_empty();
        highlights.push((
            range.clone(),
            HighlightStyle {
                color: if is_link {
                    Some(theme::accent_icon().into())
                } else if run.bold {
                    Some(theme::text())
                } else {
                    None
                },
                font_weight: run.bold.then_some(FontWeight::SEMIBOLD),
                font_style: run.italic.then_some(FontStyle::Italic),
                background_color: (run.code && !is_block).then(|| theme::text().opacity(0.09)),
                underline: is_link.then(|| UnderlineStyle {
                    thickness: px(1.),
                    color: Some(Hsla::from(theme::accent_icon()).opacity(0.35)),
                    wavy: false,
                }),
                strikethrough: run.strike.then(|| StrikethroughStyle {
                    thickness: px(1.),
                    color: None,
                }),
                fade_out: None,
            },
        ));
        if is_link {
            ranges.push(range);
            links.push(run.link.clone());
        }
    }
    let on_link = on_link.clone();
    InteractiveText::new(id, StyledText::new(text).with_highlights(highlights))
        .on_click(ranges, move |index, window, cx| {
            on_link(&links[index], window, cx)
        })
}

/// What Prism writes above the description of a project: who made it, and where else it is.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Facts {
    pub authors: String,
    /// Things worth knowing first, such as that a project was given up.
    pub notes: Vec<String>,
    /// Titles and addresses.
    pub links: Vec<(String, String)>,
}

/// Separates what Prism writes above the first line across the text from the text.
pub(crate) fn facts<'a>(name: &str, blocks: &'a [Block]) -> (Facts, &'a [Block]) {
    let Some(end) = blocks
        .iter()
        .take(8)
        .position(|block| block.kind == BlockKind::Rule)
    else {
        return (Facts::default(), blocks);
    };
    let runs: Vec<&Run> = blocks[..end].iter().flat_map(|block| &block.runs).collect();
    // The description itself can start with a heading and a line.
    if runs.first().is_none_or(|run| !run.text.starts_with(name)) {
        return (Facts::default(), blocks);
    }
    let mut facts = Facts::default();
    let mut before = String::new();
    for (index, run) in runs.iter().enumerate() {
        let text = if index == 0 {
            run.text[name.len()..].to_owned()
        } else {
            run.text.clone()
        };
        let is_about_authors = !before.contains("\n\n") && !text.contains("\n\n");
        if index == 0 && !run.link.is_empty() {
            facts.links.push(("Website".to_owned(), run.link.clone()));
        } else if is_about_authors {
            facts.authors.push_str(&text);
        } else if !run.link.is_empty() {
            let label = before.rsplit('\n').next().unwrap_or_default();
            let label = label.trim_matches(|letter: char| " -:,".contains(letter));
            let title = if run.text.starts_with("http") && !label.is_empty() {
                label
            } else {
                &run.text
            };
            facts.links.push((title.to_owned(), run.link.clone()));
        } else if run.bold {
            facts.notes.push(text.trim().to_owned());
        } else if let Some((authors, _)) = text.split_once("\n\n")
            && !before.contains("\n\n")
        {
            facts.authors.push_str(authors);
        }
        before.push_str(&text);
    }
    facts.authors = facts.authors.trim().to_owned();
    (facts, &blocks[end + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_facts_from_the_description() {
        let run = |text: &str, link: &str| Run {
            text: text.to_owned(),
            link: link.to_owned(),
            ..Run::default()
        };
        let block = |kind, runs| Block {
            kind,
            runs,
            ..Block::default()
        };
        let blocks = [
            block(
                BlockKind::Text,
                vec![
                    run("Sodium", "https://modrinth.com/mod/sodium"),
                    run("\n by ", ""),
                    run("jellysquid", "https://modrinth.com/user/jellysquid"),
                    run(", ", ""),
                    run("IMS", ""),
                    run("\n\nDonate information: ", ""),
                    run("Ko-fi", "https://ko-fi.com/a"),
                    run("\n\nExternal links:\n- Issues: ", ""),
                    run("https://example.com/issues", "https://example.com/issues"),
                ],
            ),
            block(BlockKind::Rule, vec![]),
            block(BlockKind::Text, vec![run("Fast.", "")]),
        ];
        let (facts, rest) = super::facts("Sodium", &blocks);
        assert_eq!(facts.authors, "by jellysquid, IMS");
        let titles: Vec<_> = facts.links.iter().map(|(title, _)| &**title).collect();
        assert_eq!(titles, ["Website", "Ko-fi", "Issues"]);
        assert_eq!(rest.len(), 1);

        let (facts, rest) = super::facts("Lithium", &blocks);
        assert_eq!(facts, Facts::default());
        assert_eq!(rest.len(), 3);
    }
}

//! What appears on top of everything else: the progress of a task, and questions about what is
//! going to be downloaded.

use crate::{
    backend::{Prompt, ReviewItem},
    chooser::Choice,
    icons,
    library::accent_glass,
    page::{checkbox, small_button},
    rich_text::{LinkHandler, rich_text},
    sheet::SheetState,
    theme,
    view::Launcher,
};
use havasu_ui::{
    gpui::{Animation, AnimationExt as _, AnyElement, ClickEvent, Div, FontWeight, Role, relative},
    prelude::*,
};
use std::{collections::HashSet, rc::Rc, time::Duration};

pub(crate) struct OpenPrompt {
    pub(crate) prompt: Prompt,
    pub(crate) choice: Choice,
    /// The items that stay.
    checked: HashSet<usize>,
    /// The item whose changes are shown.
    expanded: Option<usize>,
    pub(crate) sheet: SheetState,
}

impl Launcher {
    pub fn set_prompt(&mut self, mut prompt: Prompt, cx: &mut Context<Self>) {
        match &mut self.prompt {
            Some(open) if open.prompt.id == prompt.id => {
                open.choice.update(&open.prompt, &prompt);
                open.sheet.update(Some(&open.prompt), &mut prompt);
                open.prompt = prompt;
            }
            _ => {
                self.menu = None;
                let mut sheet = SheetState::default();
                sheet.update(None, &mut prompt);
                self.prompt = Some(OpenPrompt {
                    sheet,
                    checked: prompt
                        .items
                        .iter()
                        .enumerate()
                        .filter_map(|(index, item)| item.checked.then_some(index))
                        .collect(),
                    choice: Choice::new(&prompt),
                    prompt,
                    expanded: None,
                });
            }
        }
        cx.notify();
    }

    pub fn close_prompt(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.prompt.take_if(|open| open.prompt.id == id).is_some() {
            cx.notify();
        }
    }

    /// Answers a question. Only the user can stop a task, with its button.
    pub(crate) fn answer_prompt(&mut self, is_accepted: bool, cx: &mut Context<Self>) {
        if self.has_sheet() {
            // It stays until Prism says that it is closed, because it may have something to object.
            self.answer_sheet(is_accepted);
            return;
        }
        if let Some(open) = self.prompt.take_if(|open| {
            if open.prompt.choice {
                !is_accepted || open.prompt.can_accept
            } else {
                open.prompt.review && !(is_accepted && open.checked.is_empty())
            }
        }) {
            let mut checked: Vec<_> = open.checked.into_iter().collect();
            checked.sort_unstable();
            self.backend.answer(open.prompt.id, is_accepted, &checked);
            cx.notify();
        }
    }

    pub(crate) fn render_prompt(&self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let open = self.prompt.as_ref()?;
        let content = if let Some(sheet) = &open.prompt.sheet {
            self.sheet(open, sheet, window, cx)
        } else if open.prompt.choice {
            Self::version_choice(open, window, cx)
        } else if open.prompt.review {
            Self::review(open, window, cx)
        } else {
            Self::progress(&open.prompt, cx)
        };
        Some(
            div()
                .id("prompt")
                .role(Role::Dialog)
                .aria_label(open.prompt.title.clone())
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(havasu_ui::gpui::black().opacity(0.45))
                .child(content.text_color(theme::text()).glass_effect(
                    "prompt-glass",
                    Glass::regular().tint(theme::dialog()),
                    GlassShape::RoundedRectangle(px(24.)),
                ))
                .into_any_element(),
        )
    }

    fn progress(prompt: &Prompt, cx: &Context<Self>) -> Div {
        let id = prompt.id;
        div()
            .flex()
            .flex_col()
            .w(px(360.))
            .p(px(22.))
            .child(prompt_title(&prompt.title))
            .child(
                div()
                    .pt(px(5.))
                    .min_h(px(22.))
                    .text_size(px(12.5))
                    .line_height(px(17.))
                    .line_clamp(2)
                    .text_color(theme::text().opacity(0.7))
                    .child(prompt.status.clone()),
            )
            .child(progress_bar(prompt.progress).mt(px(12.)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .pt(px(12.))
                    .min_h(px(40.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(theme::secondary_text())
                            .child(prompt.details.clone()),
                    )
                    .when(!prompt.abort.is_empty(), |row| {
                        row.child(
                            small_button(
                                "abort",
                                // It may be that only a part is skipped.
                                if prompt.abort == "Abort" {
                                    "Cancel".to_owned()
                                } else {
                                    prompt.abort.clone()
                                },
                            )
                            .disabled(!prompt.can_abort)
                            .on_click(cx.listener(move |this, _, _, _| this.backend.abort(id))),
                        )
                    }),
            )
    }

    fn review(open: &OpenPrompt, window: &Window, cx: &Context<Self>) -> Div {
        let prompt = &open.prompt;
        let count = open.checked.len();
        // Only updates say what is new.
        let is_update = prompt.items.iter().any(|item| !item.changes.is_empty());
        let verb = if is_update { "Update" } else { "Download" };
        let rows = prompt
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| Self::review_item(open, index, item, cx));
        div()
            .flex()
            .flex_col()
            .w(px(480.))
            .max_h(window.viewport_size().height - px(70.))
            .p(px(22.))
            .child(prompt_title(&prompt.title))
            .child(
                div()
                    .pt(px(4.))
                    .pb(px(14.))
                    .text_size(px(12.5))
                    .line_height(px(17.))
                    .text_color(theme::text().opacity(0.7))
                    .child(prompt.status.clone()),
            )
            .child(
                div()
                    .id("review-items")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .rounded(px(14.))
                    .bg(theme::card())
                    .p(px(4.))
                    .children(rows),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .gap(px(8.))
                    .pt(px(16.))
                    .child(
                        small_button("review-cancel", "Cancel")
                            .on_click(cx.listener(|this, _, _, cx| this.answer_prompt(false, cx))),
                    )
                    .child(
                        small_button("review-accept", format!("{verb} {count}"))
                            .button_style(ButtonStyle::Custom(accent_glass()))
                            .label_color(theme::on_accent())
                            .disabled(count == 0)
                            .on_click(cx.listener(|this, _, _, cx| this.answer_prompt(true, cx))),
                    ),
            )
    }

    fn review_item(
        open: &OpenPrompt,
        index: usize,
        item: &ReviewItem,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_checked = open.checked.contains(&index);
        let is_expanded = open.expanded == Some(index);
        // What is obvious from the value needs no label.
        let details = item
            .details
            .iter()
            .map(|line| match line.split_once(": ") {
                Some(("Filename" | "Provider" | "Version Type", value)) => value,
                _ => line,
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let on_link: LinkHandler = Rc::new(|link, _, cx| {
            if link.starts_with("https://") || link.starts_with("http://") {
                cx.open_url(link);
            }
        });
        div()
            .child(
                div()
                    .id(("review-item", index))
                    .role(Role::CheckBox)
                    .aria_label(item.name.clone())
                    .flex()
                    .items_center()
                    .gap(px(11.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(11.))
                    .hover(|row| row.bg(theme::text().opacity(0.045)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(open) = &mut this.prompt {
                            if !open.checked.remove(&index) {
                                open.checked.insert(index);
                            }
                            cx.notify();
                        }
                    }))
                    .child(checkbox(is_checked))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(!is_checked, |text| text.opacity(0.55))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(item.name.clone()),
                            )
                            .child(
                                div()
                                    .line_clamp(2)
                                    .text_size(px(11.5))
                                    .line_height(px(15.5))
                                    .text_color(theme::secondary_text())
                                    .child(if item.note.is_empty() {
                                        details
                                    } else {
                                        format!("{} {details}", item.note)
                                    }),
                            ),
                    )
                    .when(!item.changes.is_empty(), |row| {
                        row.child(
                            Button::icon(
                                ("changes", index),
                                "What’s new",
                                if is_expanded {
                                    icons::DISCLOSURE
                                } else {
                                    icons::DISCLOSURE_CLOSED
                                },
                            )
                            .button_style(ButtonStyle::Borderless)
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(open) = &mut this.prompt {
                                        open.expanded =
                                            (open.expanded != Some(index)).then_some(index);
                                        cx.notify();
                                    }
                                },
                            )),
                        )
                    }),
            )
            .when(is_expanded, |place| {
                place.child(
                    div()
                        .pl(px(37.))
                        .pr(px(14.))
                        .py(px(6.))
                        .text_size(px(12.))
                        .line_height(px(17.))
                        .text_color(theme::text().opacity(0.75))
                        .children(rich_text("changes-text", &item.changes, 370., &on_link)),
                )
            })
    }
}

/// How far something is, from 0 to 1. It moves back and forth if that is negative.
pub(crate) fn progress_bar(progress: f32) -> Div {
    let bar = div().h_full().rounded_full().bg(theme::accent());
    div()
        .relative()
        .flex_none()
        .h(px(6.))
        .w_full()
        .rounded_full()
        .overflow_hidden()
        .bg(theme::text().opacity(0.12))
        .child(if progress >= 0. {
            bar.w(relative(progress.clamp(0.02, 1.))).into_any_element()
        } else {
            bar.absolute()
                .top_0()
                .w(relative(0.3))
                .with_animation(
                    "unknown-progress",
                    Animation::new(Duration::from_millis(1400)).repeat(),
                    |bar, time| bar.left(relative(time * 1.3 - 0.3)),
                )
                .into_any_element()
        })
}

pub(crate) fn prompt_title(title: &str) -> Div {
    div()
        .text_size(px(16.))
        .line_height(px(21.))
        .font_weight(FontWeight::BOLD)
        .child(title.to_owned())
}

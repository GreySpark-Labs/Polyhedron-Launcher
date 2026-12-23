//! The sheet that asks for a version: of a mod loader to install, of a part of the game, or of
//! Java.

use crate::{
    backend::{GameVersion, Prompt},
    icons::{self, icon},
    library::accent_glass,
    page::{badge, placeholder, small_button},
    prompt::{OpenPrompt, prompt_title},
    theme,
    view::{Launcher, picture},
};
use havasu_ui::{
    gpui::{
        AnyElement, ClickEvent, Div, FontWeight, Hsla, Role, ScrollStrategy, Stateful,
        UniformListScrollHandle, uniform_list,
    },
    prelude::*,
};
use std::{ops::Range, rc::Rc};

/// What the sheet knows that Prism doesn't.
#[derive(Default)]
pub(crate) struct Choice {
    query: SharedString,
    list: UniformListScrollHandle,
}

impl Choice {
    pub fn new(prompt: &Prompt) -> Self {
        let choice = Self::default();
        choice.show_selected(prompt);
        choice
    }

    /// Shows what is selected in a list that was just loaded.
    pub fn update(&mut self, before: &Prompt, after: &Prompt) {
        let kind = |prompt: &Prompt| prompt.kinds.iter().position(|kind| kind.on);
        if kind(before) != kind(after) {
            self.query = SharedString::default();
        }
        if kind(before) != kind(after)
            || before.versions.versions.len() != after.versions.versions.len()
        {
            self.show_selected(after);
        }
    }

    fn show_selected(&self, prompt: &Prompt) {
        if let Ok(selected) = usize::try_from(prompt.versions.selected) {
            self.list.scroll_to_item(selected, ScrollStrategy::Center);
        }
    }
}

/// What someone who never chose a mod loader may want to know about them.
fn about_loader(id: &str) -> &'static str {
    match id {
        "net.neoforged" => "For most large mods of Minecraft 1.20.2 and later.",
        "net.minecraftforge" => "For most mods of older versions of Minecraft.",
        "net.fabricmc.fabric-loader" => {
            "Light, and quick to support new versions. Most of its mods also need Fabric API."
        }
        "org.quiltmc.quilt-loader" => "Runs its own mods, and most of those for Fabric.",
        "com.mumfrey.liteloader" => "For small mods of Minecraft 1.12.2 and earlier.",
        _ => "",
    }
}

/// A version in a list to choose from.
pub(crate) fn version_row(index: usize, version: &GameVersion, is_selected: bool) -> Stateful<Div> {
    // The kind of most versions goes without saying.
    let kind = match version.kind.as_str() {
        "release" => String::new(),
        _ if !version.architecture.is_empty() => version.architecture.clone(),
        kind => capitalized(kind),
    };
    div()
        .id(("version", index))
        .role(Role::ListItem)
        .aria_label(version.id.clone())
        .aria_selected(is_selected)
        .flex()
        .items_center()
        .gap(px(9.))
        .w_full()
        .h(px(34.))
        .px(px(12.))
        .rounded(px(10.))
        .text_size(px(13.))
        .whitespace_nowrap()
        .when(is_selected, |row| {
            row.bg(Hsla::from(theme::accent()).opacity(0.2))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!is_selected, |row| {
            row.hover(|row| row.bg(theme::text().opacity(0.045)))
        })
        .child(div().flex_none().child(version.id.clone()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(11.5))
                .font_weight(FontWeight::NORMAL)
                .text_color(theme::secondary_text())
                .child(version.path.clone()),
        )
        .when(!kind.is_empty(), |row| {
            row.child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme::secondary_text())
                    .child(kind),
            )
        })
}

pub(crate) fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

impl Launcher {
    /// Whether a version is being chosen.
    pub(crate) fn is_choosing(&self) -> bool {
        self.prompt.as_ref().is_some_and(|open| open.prompt.choice)
    }

    fn choose_kind(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        // Otherwise, the field would keep what was searched for.
        self.focus(window, cx);
        if let Some(open) = &mut self.prompt {
            for kind in &mut open.prompt.kinds {
                kind.on = kind.id == id;
            }
            open.choice.query = SharedString::default();
            self.backend.choose_version(open.prompt.id, "kind", id);
            cx.notify();
        }
    }

    fn choose_version(&mut self, index: usize, is_final: bool, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.prompt
            && let Some(version) = open.prompt.versions.versions.get(index)
        {
            self.backend
                .choose_version(open.prompt.id, "version", &version.id);
            open.prompt.versions.selected = i64::try_from(index).unwrap_or(-1);
            open.prompt.can_accept = true;
            cx.notify();
            if is_final {
                self.answer_prompt(true, cx);
            }
        }
    }

    /// The mod loaders, next to each other.
    fn loader_tiles(prompt: &Prompt, cx: &Context<Self>) -> Option<AnyElement> {
        if prompt.kinds.is_empty() {
            return None;
        }
        let selected = prompt.kinds.iter().find(|kind| kind.on);
        let about = selected.map_or("", |kind| about_loader(&kind.id));
        let tiles = prompt.kinds.iter().map(|kind| {
            let id = kind.id.clone();
            div()
                .id(SharedString::from(kind.id.clone()))
                .role(Role::Tab)
                .aria_label(kind.title.clone())
                .aria_selected(kind.on)
                .flex()
                .flex_1()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .pt(px(10.))
                .pb(px(8.))
                .rounded(px(13.))
                .border_1()
                .text_size(px(12.))
                .line_height(px(15.))
                .map(|tile| {
                    if kind.on {
                        tile.bg(Hsla::from(theme::accent()).opacity(0.16))
                            .border_color(Hsla::from(theme::accent()).opacity(0.6))
                            .font_weight(FontWeight::SEMIBOLD)
                    } else {
                        tile.bg(theme::text().opacity(0.05))
                            .border_color(theme::text().opacity(0.))
                            .text_color(theme::text().opacity(0.75))
                            .hover(|tile| tile.bg(theme::text().opacity(0.09)))
                    }
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.choose_kind(&id, window, cx);
                }))
                .child(picture(&kind.icon, px(30.), px(30.)))
                .child(kind.title.clone())
        });
        Some(
            div()
                .flex_none()
                .pb(px(14.))
                .child(div().flex().gap(px(7.)).children(tiles))
                .child(
                    div()
                        .pt(px(9.))
                        .h(px(25.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(theme::sidebar_secondary_text())
                        .child(about),
                )
                .into_any_element(),
        )
    }

    pub(crate) fn version_choice(open: &OpenPrompt, window: &Window, cx: &Context<Self>) -> Div {
        let prompt = &open.prompt;
        let is_loader = !prompt.kinds.is_empty();
        let query = open.choice.query.to_lowercase();
        let selected = usize::try_from(prompt.versions.selected).ok();
        let versions: Rc<Vec<(usize, GameVersion)>> = Rc::new(
            prompt
                .versions
                .versions
                .iter()
                .enumerate()
                .filter(|(_, version)| {
                    version.id.to_lowercase().contains(&query)
                        || version.path.to_lowercase().contains(&query)
                })
                .map(|(index, version)| (index, version.clone()))
                .collect(),
        );
        // What would be installed has to be in sight.
        let can_accept =
            prompt.can_accept && versions.iter().any(|(index, _)| Some(*index) == selected);
        let list = if !versions.is_empty() {
            uniform_list(
                "choice-versions",
                versions.len(),
                cx.processor(move |_, range: Range<usize>, _, cx| {
                    range
                        .map(|place| {
                            let (index, version) = &versions[place];
                            let (index, is_selected) = (*index, Some(*index) == selected);
                            version_row(index, version, is_selected)
                                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                                    this.choose_version(index, event.click_count() == 2, cx);
                                }))
                                .when(version.recommended, |row| {
                                    row.child(badge("Recommended", theme::accent_icon().into()))
                                })
                                .when(is_selected, |row| {
                                    row.child(icon(icons::CHECK, 18.).color(theme::accent_icon()))
                                })
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&open.choice.list)
            .size_full()
            .into_any_element()
        } else if prompt.versions.loading {
            placeholder(icons::VERSION, "Looking for versions…", "").into_any_element()
        } else if !query.is_empty() {
            placeholder(icons::SEARCH, "Nothing found", "Try another version.").into_any_element()
        } else {
            placeholder(
                icons::VERSION,
                "No versions",
                if is_loader {
                    "There is none for this version of Minecraft. Another mod loader may have one."
                } else {
                    "None could be found."
                },
            )
            .into_any_element()
        };
        let id = prompt.id;
        div()
            .flex()
            .flex_col()
            .w(px(500.))
            .h((window.viewport_size().height - px(70.)).min(px(540.)))
            .p(px(22.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .pb(px(14.))
                    .child(prompt_title(if is_loader {
                        "Install a mod loader"
                    } else {
                        &prompt.title
                    }))
                    .child(
                        Button::icon("reload-versions", "Look for new versions", icons::RELOAD)
                            .symbol_font(px(16.), FontWeight::NORMAL)
                            .button_style(ButtonStyle::Borderless)
                            .label_color(theme::text().opacity(0.7))
                            .disabled(prompt.versions.loading)
                            .on_click(cx.listener(move |this, _, _, _| {
                                this.backend.choose_version(id, "reload", "");
                            })),
                    ),
            )
            .children(Self::loader_tiles(prompt, cx))
            .child(
                div().flex_none().pb(px(10.)).child(
                    TextField::new(
                        "choice-search",
                        "Search versions",
                        open.choice.query.clone(),
                    )
                    .placeholder("Search versions")
                    .symbol(icons::SEARCH)
                    .capsule()
                    .on_change(cx.listener(
                        |this, query: &SharedString, _, cx| {
                            if let Some(open) = &mut this.prompt {
                                open.choice.query = query.clone();
                                open.choice.list.scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            }
                        },
                    )),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(4.))
                    .rounded(px(14.))
                    .bg(theme::card())
                    .child(list),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .gap(px(8.))
                    .pt(px(16.))
                    .child(
                        small_button("choice-cancel", "Cancel")
                            .on_click(cx.listener(|this, _, _, cx| this.answer_prompt(false, cx))),
                    )
                    .child(
                        small_button(
                            "choice-accept",
                            if is_loader { "Install" } else { "Choose" },
                        )
                        .button_style(ButtonStyle::Custom(accent_glass()))
                        .label_color(theme::on_accent())
                        .disabled(!can_accept)
                        .on_click(cx.listener(|this, _, _, cx| this.answer_prompt(true, cx))),
                    ),
            )
    }
}

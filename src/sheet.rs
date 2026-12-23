//! Dialogs of Prism that have no design of their own here, from a simple question to managing skins.
//!
//! Prism describes them as a list of elements, see `backend/PrismLauncher/launcher/polyhedron/Sheets.cpp`.

use crate::{
    backend::{Element, Prompt, Sheet, SheetButton, SheetRow, SheetRows},
    form::monospace,
    icons::{self, icon},
    library::accent_glass,
    page::{card, checkbox, heading, labeled, placeholder, row_icon, small_button},
    prompt::{OpenPrompt, progress_bar, prompt_title},
    rich_text::{LinkHandler, rich_text},
    theme,
    view::{Launcher, picture},
};
use havasu_ui::{
    gpui::{
        AnyElement, ClickEvent, Div, FontWeight, Hsla, KeyDownEvent, ListHorizontalSizingBehavior,
        Role, ScrollHandle, ScrollStrategy, Toggled, UniformListScrollHandle, canvas, uniform_list,
    },
    prelude::*,
};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    collections::HashSet,
    ops::Range,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

const PADDING: f32 = 22.;
const GAP: f32 = 12.;
const LIST_PADDING: f32 = 4.;
/// How wide the controls on the right of a row are.
const CONTROL_WIDTH: f32 = 236.;
/// What is left of this may be below the buttons of the window,
const WINDOW_BUTTONS_WIDTH: f32 = 90.;
/// which are in a toolbar as high as this.
const TOOLBAR_HEIGHT: f32 = 52.;
/// How long a sheet takes to get as tall as its new content.
const RESIZING: Duration = Duration::from_millis(280);

/// What only this side knows about an open sheet.
#[derive(Default)]
pub(crate) struct SheetState {
    /// The number of the last thing that was done.
    number: u64,
    /// What Prism may not have heard of when it described the sheet.
    pending: Vec<Change>,
    /// The titles of the folded elements that are open.
    unfolded: HashSet<String>,
    log: UniformListScrollHandle,
    /// Whether what had the focus before has lost it.
    pub(crate) has_focus: bool,
    /// How tall the sheet was when it was last drawn.
    height: Rc<Cell<f32>>,
    /// Where its elements are.
    content: ScrollHandle,
    resizing: Option<Resizing>,
}

/// A sheet on its way from one height to another.
struct Resizing {
    from: f32,
    /// When it was first drawn with its new content.
    start: Cell<Option<Instant>>,
}

impl Resizing {
    /// How far it is, from 0 to 1.
    fn progress(&self) -> f32 {
        let start = self.start.get().unwrap_or_else(|| {
            let now = Instant::now();
            self.start.set(Some(now));
            now
        });
        let time = (start.elapsed().as_secs_f32() / RESIZING.as_secs_f32()).min(1.);
        1. - (1. - time).powi(3)
    }
}

struct Change {
    number: u64,
    control: String,
    value: Value,
    /// The row that it is about, if the control is a list.
    row: Option<String>,
}

impl SheetState {
    /// Brings a description up to date with what was done since.
    pub(crate) fn update(&mut self, before: Option<&Prompt>, prompt: &mut Prompt) {
        let Some(sheet) = &mut prompt.sheet else {
            return;
        };
        // Such as when the credits, which fill the sheet, replace a few lines of text.
        if let Some(before) = before.and_then(|prompt| prompt.sheet.as_ref())
            && is_filled(&before.elements) != is_filled(&sheet.elements)
            && self.height.get() > 0.
        {
            self.resizing = Some(Resizing {
                from: self.height.get(),
                start: Cell::default(),
            });
        }
        self.pending.retain(|change| change.number > sheet.number);
        for change in &self.pending {
            change.apply(&mut sheet.elements);
        }
        let count = |sheet: &Sheet| {
            let log = sheet.elements.iter().find(|element| element.follow);
            log.map_or(0, |log| log.lines().count())
        };
        let known = before
            .and_then(|prompt| prompt.sheet.as_ref())
            .map_or(0, count);
        let lines = count(sheet);
        // The newest line is the interesting one, unless someone reads the others already.
        if lines > 0 && (known == 0 || lines < known) {
            self.log.scroll_to_item(lines - 1, ScrollStrategy::Bottom);
        }
    }
}

impl Change {
    fn apply(&self, elements: &mut [Element]) {
        for element in elements {
            self.apply(&mut element.elements);
            self.apply(&mut element.right);
            if let Some(all) = &mut element.all {
                self.apply(std::slice::from_mut(all));
            }
            if element.id != self.control {
                continue;
            }
            if let Some(key) = &self.row {
                for row in Arc::make_mut(&mut element.rows.0) {
                    let is_it = row.key == *key;
                    if self.value != "check" {
                        row.selected = is_it;
                    } else if is_it && let Some(check) = &mut row.check {
                        *check = if *check == 2 { 0 } else { 2 };
                    }
                }
                continue;
            }
            match &self.value {
                Value::Bool(is_on) => element.on = *is_on,
                Value::String(text) => element.value.clone_from(text),
                Value::Number(number) => {
                    let number = number.as_i64().unwrap_or(0);
                    if element.kind == "number" {
                        element.number = number;
                    } else {
                        element.selected = number;
                        if let Some(option) = usize::try_from(number)
                            .ok()
                            .and_then(|index| element.options.get(index))
                            .filter(|_| element.kind == "combo")
                        {
                            element.value.clone_from(option);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// How tall a list wants to be, if it is so short that all of it can be shown.
fn short_height(elements: &[Element], element: &Element) -> Option<f32> {
    // It would jump around while someone searches.
    if elements.iter().any(|element| element.kind == "search") {
        return None;
    }
    let rows = &element.rows.0;
    let height = match element.kind.as_str() {
        "list" if !rows.is_empty() && !is_tree(rows) => {
            rows.len() as f32 * row_height(rows) + 2. * LIST_PADDING
        }
        _ => return None,
    };
    (height <= 300.).then_some(height)
}

/// Whether the rows are files and folders.
fn is_tree(rows: &[SheetRow]) -> bool {
    rows.iter().any(|row| row.folder || row.depth > 0)
}

/// Files have their size on the right, and others more to say below their name.
fn row_height(rows: &[SheetRow]) -> f32 {
    if !is_tree(rows) && rows.iter().any(|row| !row.detail.is_empty()) {
        48.
    } else {
        34.
    }
}

/// Whether an element fills the space that the others leave, and scrolls on its own.
fn is_flexible(element: &Element) -> bool {
    matches!(
        element.kind.as_str(),
        "list" | "grid" | "log" | "document" | "columns"
    )
}

/// Whether a sheet with these elements is as tall as it can be.
fn is_filled(elements: &[Element]) -> bool {
    elements
        .iter()
        .any(|element| is_flexible(element) && short_height(elements, element).is_none())
}

fn open_links() -> LinkHandler {
    Rc::new(|link, _, cx| open_link(link, cx))
}

fn open_link(link: &str, cx: &App) {
    if link.starts_with("https://") || link.starts_with("http://") {
        cx.open_url(link);
    }
}

fn id_of(element: &Element) -> SharedString {
    SharedString::from(element.id.clone())
}

impl Launcher {
    fn open_sheet(&self) -> Option<(&OpenPrompt, &Sheet)> {
        let open = self.prompt.as_ref()?;
        Some((open, open.prompt.sheet.as_ref()?))
    }

    pub(crate) fn has_sheet(&self) -> bool {
        self.open_sheet().is_some()
    }

    /// Does something in the sheet.
    fn act_in_sheet(&mut self, act: &str, control: &str, row: Option<&SheetRow>, value: Value) {
        let Some(open) = &mut self.prompt else {
            return;
        };
        open.sheet.number += 1;
        let mut message = json!({
            "act": act, "control": control, "value": value, "seq": open.sheet.number,
        });
        if let Some(row) = row {
            message["row"] = json!(row.key);
            message["title"] = json!(row.title);
        }
        self.backend.answer_sheet(open.prompt.id, message);
        // The rest only shows once Prism has done it.
        if act == "set" || (act == "row" && value != "unfold") {
            let change = Change {
                number: open.sheet.number,
                control: control.to_owned(),
                value,
                row: row.map(|row| row.key.clone()),
            };
            if let Some(sheet) = &mut open.prompt.sheet {
                change.apply(&mut sheet.elements);
            }
            open.sheet.pending.push(change);
        }
    }

    fn set_in_sheet(&mut self, control: &str, value: Value, cx: &mut Context<Self>) {
        self.act_in_sheet("set", control, None, value);
        cx.notify();
    }

    fn press_in_sheet(&mut self, control: &str) {
        self.act_in_sheet("press", control, None, Value::Null);
    }

    /// Presses the main button, or does what closing the sheet does.
    pub(crate) fn answer_sheet(&mut self, is_accepted: bool) {
        if !is_accepted {
            self.act_in_sheet("cancel", "", None, Value::Null);
            return;
        }
        // Prism knows better whether it can be used, because it may not have been told yet.
        let main = self.open_sheet().and_then(|(_, sheet)| {
            let main = sheet.buttons.iter().find(|button| button.role == "default");
            main.map(|button| button.id.clone())
        });
        if let Some(main) = main {
            self.press_in_sheet(&main);
        }
    }

    /// Whether the sheet knows what to do with files that are dropped.
    pub(crate) fn drop_into_sheet(&mut self, paths: &[std::path::PathBuf]) {
        if self
            .open_sheet()
            .is_some_and(|(_, sheet)| sheet.takes_files)
        {
            self.act_in_sheet("drop", "", None, json!(paths));
        }
    }

    pub(crate) fn sheet(
        &self,
        open: &OpenPrompt,
        sheet: &Sheet,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let viewport = window.viewport_size();
        let (width, height): (f32, f32) = match sheet.size.as_str() {
            "alert" => (400., 560.),
            "wide" => (560., 600.),
            "news" => (660., 500.),
            "large" => (740., 620.),
            _ => (470., 640.),
        };
        let width = width.min(f32::from(viewport.width) - 48.);
        // The buttons of the window stay visible.
        let is_below_buttons = (f32::from(viewport.width) - width) / 2. < WINDOW_BUTTONS_WIDTH;
        let margin = if is_below_buttons {
            TOOLBAR_HEIGHT
        } else {
            28.
        };
        let height = height.min(f32::from(viewport.height) - 2. * margin);
        let elements = &sheet.elements;
        let has_flexible = is_filled(elements);
        let current_height = Self::resized_height(&open.sheet, has_flexible, height, window, cx);
        let last_height = open.sheet.height.clone();
        let inner = width - 2. * PADDING;
        let symbol = match sheet.symbol.as_str() {
            "warning" => Some((icons::WARNING, Hsla::from(theme::warning()))),
            "error" => Some((icons::WARNING, Hsla::from(theme::destructive()))),
            "question" => Some((icons::HELP, Hsla::from(theme::accent_icon()))),
            "info" => Some((icons::INFO, Hsla::from(theme::accent_icon()))),
            _ => None,
        };
        let mut is_first_field = true;
        let elements: Vec<_> = sheet
            .elements
            .iter()
            .enumerate()
            .map(|(index, element)| {
                if let Some(height) = short_height(elements, element) {
                    let list = Self::sheet_list(element, cx);
                    return div()
                        .flex()
                        .flex_none()
                        .flex_col()
                        .h(px(height))
                        .child(list)
                        .into_any_element();
                }
                self.sheet_element(open, element, index, inner, &mut is_first_field, cx)
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .w(px(width))
            .relative()
            .max_h(px(height))
            // Lists have as much room as there is, whatever is in them.
            .when(has_flexible, |place| place.h(px(height)))
            .when_some(current_height, |place, height| place.h(px(height)))
            .p(px(PADDING))
            .child(
                canvas(
                    move |bounds, _, _| last_height.set(bounds.size.height.into()),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .pb(px(GAP))
                    .children(symbol.map(|(symbol, color)| icon(symbol, 26.).color(color)))
                    .child(prompt_title(&sheet.title).flex_1().min_w_0()),
            )
            .child(
                div()
                    .id(("sheet-elements", open.prompt.id.unsigned_abs()))
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .min_h_0()
                    .when(has_flexible, |place| place.flex_1())
                    // The buttons stay at the bottom while it shrinks.
                    .when(!has_flexible && current_height.is_some(), |place| {
                        place.flex_grow_1()
                    })
                    .overflow_y_scroll()
                    .track_scroll(&open.sheet.content)
                    .children(elements),
            )
            .children(Self::sheet_buttons(&sheet.buttons, cx))
    }

    /// How tall the sheet is right now, if it is on its way to another height.
    fn resized_height(
        state: &SheetState,
        is_filled: bool,
        most: f32,
        window: &Window,
        cx: &App,
    ) -> Option<f32> {
        let resizing = state.resizing.as_ref()?;
        if cx.reduce_motion() {
            return None;
        }
        let progress = resizing.progress();
        if progress >= 1. {
            return None;
        }
        window.request_animation_frame();
        // The new content is only measured once it was drawn, and nothing has moved until then.
        let target = if is_filled || progress == 0. {
            most
        } else {
            let content = &state.content;
            let top = content.bounds_for_item(0).map(|first| first.top());
            let bottom = (0..)
                .map_while(|index| content.bounds_for_item(index))
                .last()
                .map(|last| last.bottom());
            let natural = top
                .zip(bottom)
                .map_or(0., |(top, bottom)| f32::from(bottom - top));
            let others = state.height.get() - f32::from(content.bounds().size.height);
            (others + natural).min(most)
        };
        Some(resizing.from + (target - resizing.from) * progress)
    }

    fn sheet_buttons(buttons: &[SheetButton], cx: &Context<Self>) -> Option<Div> {
        let is_side = |button: &&SheetButton| button.role == "side";
        let group = || div().flex().flex_wrap().items_center().gap(px(8.));
        (!buttons.is_empty()).then(|| {
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .pt(px(18.))
                .child(
                    group().children(
                        buttons
                            .iter()
                            .filter(is_side)
                            .map(|button| Self::sheet_button(button, cx)),
                    ),
                )
                .child(
                    group().flex_1().justify_end().children(
                        buttons
                            .iter()
                            .filter(|button| !is_side(button))
                            .map(|button| Self::sheet_button(button, cx)),
                    ),
                )
        })
    }

    fn sheet_button(button: &SheetButton, cx: &Context<Self>) -> Button {
        let id = button.id.clone();
        small_button(SharedString::from(id.clone()), button.title.clone())
            .map(|place| match button.role.as_str() {
                "default" => place
                    .button_style(ButtonStyle::Custom(accent_glass()))
                    .label_color(theme::on_accent()),
                "destructive" => place
                    .button_style(ButtonStyle::Custom(
                        Glass::regular()
                            .tint(theme::destructive_fill())
                            .interactive(),
                    ))
                    .label_color(havasu_ui::gpui::white()),
                _ => place,
            })
            .disabled(!button.enabled)
            .on_click(cx.listener(move |this, _, _, _| this.press_in_sheet(&id)))
    }

    /// An element of a sheet, which is `width` points wide.
    #[expect(clippy::too_many_lines, reason = "it is one short part for each kind")]
    fn sheet_element(
        &self,
        open: &OpenPrompt,
        element: &Element,
        index: usize,
        width: f32,
        is_first_field: &mut bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let id = id_of(element);
        match element.kind.as_str() {
            "text" => Self::sheet_text(element, index, width),
            "document" => div()
                .id(("sheet-document", index))
                .flex_1()
                .min_h(px(120.))
                .overflow_y_scroll()
                .rounded(px(14.))
                .bg(theme::card())
                .px(px(16.))
                .py(px(13.))
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(theme::text().opacity(0.85))
                .children(rich_text(
                    "sheet-document-text",
                    &element.blocks,
                    width - 32.,
                    &open_links(),
                ))
                .into_any_element(),
            "log" => Self::sheet_log(open, element),
            "list" => Self::sheet_list(element, cx),
            "grid" => Self::sheet_grid(element, width, cx),
            "search" => div()
                .flex_none()
                .child(
                    self.sheet_field(element, is_first_field, cx)
                        .symbol(icons::SEARCH)
                        .capsule(),
                )
                .into_any_element(),
            "field" if element.title.is_empty() => {
                Self::submitting(self.sheet_field(element, is_first_field, cx), element, cx)
                    .into_any_element()
            }
            "combo" if element.title.is_empty() => {
                Self::submitting(self.sheet_combo(element, is_first_field, cx), element, cx)
                    .into_any_element()
            }
            "segments" if element.title.is_empty() => Self::sheet_options(element, cx),
            "card" => {
                let rows: Vec<_> = element
                    .elements
                    .iter()
                    .map(|row| self.sheet_row(row, is_first_field, cx))
                    .collect();
                div()
                    .flex_none()
                    .when(!element.title.is_empty(), |place| {
                        place.child(heading(element.title.clone()))
                    })
                    .child(card(rows))
                    .into_any_element()
            }
            "folded" => {
                let is_open = open.sheet.unfolded.contains(&element.title);
                let title = element.title.clone();
                let rows: Vec<_> = if is_open {
                    let rows = element.elements.iter();
                    rows.map(|row| self.sheet_row(row, is_first_field, cx))
                        .collect()
                } else {
                    Vec::new()
                };
                div()
                    .flex_none()
                    .child(
                        div()
                            .id(("sheet-fold", index))
                            .role(Role::Button)
                            .aria_label(title.clone())
                            .aria_expanded(is_open)
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .px(px(8.))
                            .h(px(28.))
                            .rounded(px(9.))
                            .hover(|place| place.bg(theme::text().opacity(0.045)))
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::secondary_text())
                            .child(icon(
                                if is_open {
                                    icons::DISCLOSURE
                                } else {
                                    icons::DISCLOSURE_CLOSED
                                },
                                18.,
                            ))
                            .child(title.clone())
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if let Some(open) = &mut this.prompt {
                                    let unfolded = &mut open.sheet.unfolded;
                                    if !unfolded.remove(&title) {
                                        unfolded.insert(title.clone());
                                    }
                                    cx.notify();
                                }
                            })),
                    )
                    .when(is_open, |place| place.child(card(rows).mt(px(5.))))
                    .into_any_element()
            }
            "checks" => Self::sheet_checks(element, cx),
            "columns" => {
                let left_width = element.width;
                let right_width = width - left_width - 18.;
                let mut side = |elements: &[Element], width: f32, offset: usize| -> Vec<_> {
                    elements
                        .iter()
                        .enumerate()
                        .map(|(place, element)| {
                            let index = (index + 1) * 100 + offset + place;
                            self.sheet_element(open, element, index, width, is_first_field, cx)
                        })
                        .collect()
                };
                let left = side(&element.elements, left_width, 0);
                let right = side(&element.right, right_width, 50);
                let column = || div().flex().flex_col().gap(px(GAP)).h_full().min_h_0();
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(200.))
                    .gap(px(18.))
                    .child(
                        column()
                            .id(("sheet-left", index))
                            .flex_none()
                            .w(px(left_width))
                            .overflow_y_scroll()
                            .children(left),
                    )
                    .child(column().flex_1().min_w_0().children(right))
                    .into_any_element()
            }
            "actions" => div()
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .when(!element.title.is_empty(), |place| {
                    place.child(
                        div()
                            .px(px(4.))
                            .text_size(px(12.5))
                            .text_color(theme::secondary_text())
                            .child(element.title.clone()),
                    )
                })
                .children(
                    element
                        .buttons
                        .iter()
                        .map(|button| Self::sheet_button(button, cx)),
                )
                .into_any_element(),
            "main-action" => {
                let control = element.id.clone();
                div()
                    .flex()
                    .flex_none()
                    .justify_center()
                    .py(px(8.))
                    .child(
                        Button::new(id, element.title.clone())
                            .symbol(icons::PERSON)
                            .button_style(ButtonStyle::Custom(accent_glass()))
                            .control_size(ControlSize::ExtraLarge)
                            .label_color(theme::on_accent())
                            .disabled(!element.enabled)
                            .on_click(
                                cx.listener(move |this, _, _, _| this.press_in_sheet(&control)),
                            ),
                    )
                    .into_any_element()
            }
            "separator" => {
                let line = || div().flex_1().h(px(0.5)).bg(theme::text().opacity(0.14));
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(12.))
                    .text_size(px(11.5))
                    .text_color(theme::secondary_text())
                    .child(line())
                    .child(element.title.clone())
                    .child(line())
                    .into_any_element()
            }
            "code" => Self::sheet_code(element, width, cx),
            "progress" => div()
                .flex_none()
                .child(
                    div()
                        .pb(px(10.))
                        .text_size(px(12.5))
                        .line_height(px(17.))
                        .text_color(theme::text().opacity(0.7))
                        .child(element.title.clone()),
                )
                .child(progress_bar(element.progress))
                .into_any_element(),
            "picture" => div()
                .flex()
                .flex_none()
                .justify_center()
                .child(picture(
                    &element.path,
                    px(element.width),
                    px(element.height),
                ))
                .into_any_element(),
            "header" => div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(16.))
                .child(picture(&element.path, px(64.), px(64.)))
                .child(
                    div()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(20.))
                                .line_height(px(26.))
                                .font_weight(FontWeight::BOLD)
                                .child(element.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(17.))
                                .text_color(theme::secondary_text())
                                .child(element.detail.clone()),
                        ),
                )
                .into_any_element(),
            "identity" => {
                let press = element.press.clone();
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .id("sheet-icon")
                            .role(Role::Button)
                            .aria_label("Choose an icon")
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(64.))
                            .child(picture(&element.path, px(46.), px(46.)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, _| {
                                this.press_in_sheet(&press);
                            }))
                            .glass_effect(
                                "sheet-icon-glass",
                                Glass::regular().interactive(),
                                GlassShape::RoundedRectangle(px(16.)),
                            ),
                    )
                    .child(
                        Self::submitting(
                            self.sheet_field(element, is_first_field, cx),
                            element,
                            cx,
                        )
                        .flex_1(),
                    )
                    .into_any_element()
            }
            "steps" => div()
                .flex()
                .flex_none()
                .gap(px(6.))
                .children((0..element.most).map(|step| {
                    div()
                        .h(px(4.))
                        .flex_1()
                        .rounded_full()
                        .bg(if step <= element.number {
                            Hsla::from(theme::accent())
                        } else {
                            theme::text().opacity(0.12)
                        })
                }))
                .into_any_element(),
            _ => div()
                .flex_none()
                .child(card([self.sheet_row(element, is_first_field, cx)]))
                .into_any_element(),
        }
    }

    fn sheet_text(element: &Element, index: usize, width: f32) -> AnyElement {
        let is_empty = element
            .blocks
            .iter()
            .all(|block| block.runs.iter().all(|run| run.text.trim().is_empty()));
        if is_empty {
            return div().into_any_element();
        }
        let (size, line, color) = match element.tone.as_str() {
            "heading" => (17., 23., theme::text()),
            "note" => (11.5, 16., theme::secondary_text().into()),
            "secondary" => (12.5, 17.5, theme::text().opacity(0.7)),
            "error" => (12.5, 17.5, theme::destructive().into()),
            _ => (13., 18.5, theme::text().opacity(0.88)),
        };
        div()
            .flex_none()
            .text_size(px(size))
            .line_height(px(line))
            .text_color(color)
            .when(element.tone == "heading", |text| {
                text.font_weight(FontWeight::BOLD)
            })
            // Paragraphs leave some room below, even the last one.
            .child(div().mb(px(-9.)).children(rich_text(
                &format!("sheet-text/{index}"),
                &element.blocks,
                width,
                &open_links(),
            )))
            .into_any_element()
    }

    fn sheet_log(open: &OpenPrompt, element: &Element) -> AnyElement {
        let lines: Arc<str> = Arc::from(element.value.as_str());
        let starts: Rc<Vec<(usize, usize)>> = Rc::new(
            element
                .lines()
                .map(|line| {
                    let start = line.as_ptr() as usize - element.value.as_ptr() as usize;
                    (start, start + line.len())
                })
                .collect(),
        );
        div()
            .flex_1()
            .min_h(px(120.))
            .rounded(px(14.))
            .overflow_hidden()
            .bg(theme::log_background())
            .px(px(12.))
            .py(px(9.))
            .font_family(monospace())
            .text_size(px(11.))
            .line_height(px(16.))
            .child(
                uniform_list(
                    "sheet-log",
                    starts.len(),
                    move |range: Range<usize>, _, _| {
                        range
                            .map(|index| {
                                let (start, end) = starts[index];
                                let line = SharedString::from(lines[start..end].to_owned());
                                div().h(px(16.)).whitespace_nowrap().child(line)
                            })
                            .collect::<Vec<_>>()
                    },
                )
                .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                .track_scroll(&open.sheet.log)
                .size_full(),
            )
            .into_any_element()
    }

    fn sheet_list(element: &Element, cx: &Context<Self>) -> AnyElement {
        let SheetRows(rows) = &element.rows;
        let rows = rows.clone();
        let control = element.id.clone();
        let has_icons = rows.iter().any(|row| !row.icon.is_empty());
        let (is_tree, height) = (is_tree(&rows), row_height(&rows));
        let rows_height = if rows.is_empty() {
            130.
        } else {
            rows.len() as f32 * height
        };
        let content = if rows.is_empty() {
            placeholder(icons::CONTENT, "Nothing here", "").into_any_element()
        } else {
            uniform_list(
                SharedString::from(format!("list/{control}")),
                rows.len(),
                cx.processor(move |_, range: Range<usize>, _, cx| {
                    range
                        .map(|index| {
                            Self::sheet_list_row(
                                &control,
                                &rows[index],
                                height,
                                is_tree,
                                has_icons,
                                cx,
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .size_full()
            .into_any_element()
        };
        div()
            .flex_1()
            // Shorter ones have a height of their own.
            .min_h(px((rows_height + 2. * LIST_PADDING).min(130.)))
            .rounded(px(14.))
            .overflow_hidden()
            .bg(theme::card())
            .p(px(LIST_PADDING))
            .child(content)
            .into_any_element()
    }

    fn sheet_list_row(
        control: &str,
        row: &SheetRow,
        height: f32,
        is_tree: bool,
        has_icons: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        // Found files need nothing to be done, and the others have a button.
        let is_plain = control == "blocked";
        let is_selected = row.selected && row.check.is_none() && !is_plain;
        let click = {
            let (control, row) = (control.to_owned(), row.clone());
            cx.listener(move |this, event: &ClickEvent, _, cx| {
                let what = if row.check.is_some() {
                    "check"
                } else if event.click_count() == 2 {
                    "open"
                } else {
                    "select"
                };
                this.act_in_sheet("row", &control, Some(&row), json!(what));
                cx.notify();
            })
        };
        let detail = |text: &str| {
            div()
                .truncate()
                .text_size(px(11.5))
                .line_height(px(15.))
                .text_color(theme::secondary_text())
                .child(text.to_owned())
        };
        div()
            .id(SharedString::from(format!("{control}/{}", row.key)))
            .role(if row.check.is_some() {
                Role::CheckBox
            } else {
                Role::ListItem
            })
            .aria_label(row.title.clone())
            .aria_selected(is_selected)
            .when_some(row.check, |place, check| {
                place.aria_toggled(match check {
                    0 => Toggled::False,
                    1 => Toggled::Mixed,
                    _ => Toggled::True,
                })
            })
            .flex()
            .items_center()
            .gap(px(9.))
            .w_full()
            .h(px(height))
            .px(px(10.))
            .pl(px(10. + 18. * row.depth as f32))
            .rounded(px(10.))
            .when(is_selected, |place| {
                place.bg(Hsla::from(theme::accent()).opacity(0.2))
            })
            .when(!row.enabled, |place| place.opacity(0.45))
            .when(row.enabled && !is_plain, |place| {
                place
                    .when(!is_selected, |place| {
                        place.hover(|place| place.bg(theme::text().opacity(0.045)))
                    })
                    .on_click(click)
            })
            .when(is_tree, |place| {
                let fold = div().flex_none().size(px(18.));
                if !row.folder {
                    return place.child(fold);
                }
                let (control, folder) = (control.to_owned(), row.clone());
                place.child(
                    fold.id("fold")
                        .role(Role::Button)
                        .aria_label("Show what is inside")
                        .aria_expanded(row.open)
                        .child(icon(
                            if row.open {
                                icons::DISCLOSURE
                            } else {
                                icons::DISCLOSURE_CLOSED
                            },
                            18.,
                        ))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.act_in_sheet("row", &control, Some(&folder), json!("unfold"));
                        })),
                )
            })
            .children(row.check.map(|check| {
                if check == 1 {
                    // Only some of what is in the folder.
                    checkbox(false).child(
                        div()
                            .w(px(8.))
                            .h(px(2.))
                            .rounded_full()
                            .bg(theme::accent_icon()),
                    )
                } else {
                    checkbox(check == 2)
                }
            }))
            .when(is_plain, |place| {
                place.child(if row.done {
                    icon(icons::CHECK, 18.).color(theme::accent_icon())
                } else {
                    icon(icons::DOWNLOAD, 18.).color(theme::secondary_text())
                })
            })
            .when(is_tree && row.folder, |place| {
                place.child(icon(icons::FOLDER, 18.).color(theme::accent_icon()))
            })
            .when(has_icons, |place| {
                place.child(row_icon(
                    &row.icon,
                    icons::CONTENT,
                    px(height - 18.),
                    !row.enabled,
                ))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(17.))
                            .when(is_selected, |title| title.font_weight(FontWeight::SEMIBOLD))
                            .child(row.title.clone()),
                    )
                    .when(!is_tree && !row.detail.is_empty(), |place| {
                        place.child(detail(&row.detail))
                    }),
            )
            .when(is_tree && !row.detail.is_empty(), |place| {
                place.child(detail(&row.detail).flex_none())
            })
            .when(!row.link.is_empty(), |place| {
                let link = row.link.clone();
                place.child(
                    small_button("link", "Open Page")
                        .on_click(move |_, _, cx| open_link(&link, cx)),
                )
            })
            .when(is_selected, |place| {
                place.child(icon(icons::CHECK, 18.).color(theme::accent_icon()))
            })
            .into_any_element()
    }

    fn sheet_grid(element: &Element, width: f32, cx: &Context<Self>) -> AnyElement {
        const TILE: f32 = 96.;
        const HEIGHT: f32 = 100.;
        let SheetRows(rows) = &element.rows;
        let rows = rows.clone();
        let control = element.id.clone();
        let columns = (((width - 16.) / TILE).floor() as usize).max(1);
        let content = if rows.is_empty() {
            placeholder(icons::SEARCH, "Nothing here", "").into_any_element()
        } else {
            uniform_list(
                SharedString::from(format!("grid/{control}")),
                rows.len().div_ceil(columns),
                cx.processor(move |_, range: Range<usize>, _, cx| {
                    range
                        .map(|line| {
                            let end = ((line + 1) * columns).min(rows.len());
                            let missing = (line + 1) * columns - end;
                            div()
                                .flex()
                                .w_full()
                                .h(px(HEIGHT))
                                .children(
                                    rows[line * columns..end]
                                        .iter()
                                        .map(|row| Self::sheet_tile(&control, row, cx)),
                                )
                                .children((0..missing).map(|_| div().flex_1()))
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .size_full()
            .into_any_element()
        };
        div()
            .flex_1()
            .min_h(px(150.))
            .rounded(px(14.))
            .overflow_hidden()
            .bg(theme::card())
            .p(px(8.))
            .child(content)
            .into_any_element()
    }

    fn sheet_tile(control: &str, row: &SheetRow, cx: &Context<Self>) -> AnyElement {
        let (id, tile) = (control.to_owned(), row.clone());
        div()
            .id(SharedString::from(format!("{control}/{}", row.key)))
            .role(Role::ListItem)
            .aria_label(row.title.clone())
            .aria_selected(row.selected)
            .flex()
            .flex_1()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .min_w_0()
            .h(px(96.))
            .px(px(5.))
            .rounded(px(12.))
            .border_1()
            .map(|place| {
                if row.selected {
                    place
                        .bg(Hsla::from(theme::accent()).opacity(0.16))
                        .border_color(Hsla::from(theme::accent()).opacity(0.6))
                        .font_weight(FontWeight::SEMIBOLD)
                } else {
                    place
                        .border_color(theme::text().opacity(0.))
                        .hover(|place| place.bg(theme::text().opacity(0.06)))
                }
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                let what = if event.click_count() == 2 {
                    "open"
                } else {
                    "select"
                };
                this.act_in_sheet("row", &id, Some(&tile), json!(what));
                cx.notify();
            }))
            .child(picture(&row.icon, px(52.), px(52.)))
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_center()
                    .text_size(px(11.5))
                    .line_height(px(15.))
                    .child(row.title.clone()),
            )
            .into_any_element()
    }

    /// Checkboxes in two columns, with one for all of them.
    fn sheet_checks(element: &Element, cx: &Context<Self>) -> AnyElement {
        let check = |element: &Element| {
            let (id, is_on) = (element.id.clone(), element.on);
            div()
                .id(SharedString::from(id.clone()))
                .role(Role::CheckBox)
                .aria_label(element.title.clone())
                .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
                .flex()
                .items_center()
                .gap(px(9.))
                .h(px(32.))
                .px(px(10.))
                .rounded(px(10.))
                .text_size(px(13.))
                .child(checkbox(is_on))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(element.title.clone()),
                )
                .map(|place| {
                    if element.enabled {
                        place
                            .hover(|place| place.bg(theme::text().opacity(0.045)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.set_in_sheet(&id, json!(!is_on), cx);
                            }))
                    } else {
                        place.opacity(0.45)
                    }
                })
        };
        div()
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(5.))
                    .child(heading(element.title.clone()).pb(px(0.)))
                    .children(element.all.as_deref().map(&check)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .rounded(px(14.))
                    .bg(theme::card())
                    .p(px(4.))
                    .children(
                        element
                            .elements
                            .iter()
                            .map(|element| check(element).w(havasu_ui::gpui::relative(0.5))),
                    ),
            )
            .into_any_element()
    }

    /// One of several options. Those that say more than a word or two are below each other.
    fn sheet_options(element: &Element, cx: &Context<Self>) -> AnyElement {
        let length: usize = element
            .options
            .iter()
            .map(|option| option.chars().count())
            .sum();
        if length <= 44 {
            return div()
                .flex_none()
                .child(Self::sheet_segments(element, cx))
                .into_any_element();
        }
        let selected = usize::try_from(element.selected).ok();
        let rows = element.options.iter().enumerate().map(|(index, option)| {
            let (id, is_selected) = (element.id.clone(), Some(index) == selected);
            div()
                .id(("sheet-option", index))
                .role(Role::RadioButton)
                .aria_label(option.clone())
                .aria_toggled(if is_selected {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .flex()
                .items_center()
                .gap(px(11.))
                .px(px(14.))
                .py(px(12.))
                .text_size(px(13.))
                .line_height(px(17.))
                .hover(|row| row.bg(theme::text().opacity(0.045)))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .rounded_full()
                        .map(|place| {
                            if is_selected {
                                place
                                    .bg(theme::accent())
                                    .child(div().size(px(6.)).rounded_full().bg(theme::on_accent()))
                            } else {
                                place
                                    .border_1()
                                    .border_color(theme::text().opacity(0.25))
                                    .bg(theme::well())
                            }
                        }),
                )
                .child(div().flex_1().min_w_0().child(option.clone()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_in_sheet(&id, json!(index), cx);
                }))
                .into_any_element()
        });
        div().flex_none().child(card(rows)).into_any_element()
    }

    fn sheet_segments(element: &Element, cx: &Context<Self>) -> impl IntoElement + use<> {
        let id = element.id.clone();
        SegmentedPicker::new(
            id_of(element),
            element.options.iter().cloned(),
            usize::try_from(element.selected).unwrap_or(0),
        )
        .on_change(cx.listener(move |this, index: &usize, _, cx| {
            this.set_in_sheet(&id, json!(index), cx);
        }))
    }

    /// The code to sign in on another device.
    fn sheet_code(element: &Element, width: f32, cx: &Context<Self>) -> AnyElement {
        let id = element.id.clone();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .rounded(px(14.))
            .bg(theme::card())
            .p(px(14.))
            .child(
                // Cameras want it dark on light, with some room around it.
                div()
                    .flex_none()
                    .p(px(7.))
                    .rounded(px(10.))
                    .bg(havasu_ui::gpui::white())
                    .child(picture(&element.path, px(104.), px(104.))),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .gap(px(10.))
                    .min_w_0()
                    .text_size(px(12.5))
                    .line_height(px(17.))
                    .child(div().mb(px(-9.)).children(rich_text(
                        "sheet-code-text",
                        &element.blocks,
                        width - 162.,
                        &open_links(),
                    )))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                div()
                                    .font_family(monospace())
                                    .text_size(px(21.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(element.value.clone()),
                            )
                            .child(small_button(id_of(element), "Copy").on_click(
                                cx.listener(move |this, _, _, _| this.press_in_sheet(&id)),
                            )),
                    ),
            )
            .into_any_element()
    }

    /// A row of a card.
    fn sheet_row(
        &self,
        element: &Element,
        is_first_field: &mut bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let id = element.id.clone();
        let row = |control: AnyElement| {
            labeled(element.title.clone(), element.detail.clone(), control)
                .when(!element.enabled, |row| row.opacity(0.45))
        };
        match element.kind.as_str() {
            "toggle" => row(
                Toggle::new(id_of(element), element.title.clone(), element.on)
                    .when(element.enabled, |toggle| {
                        toggle.on_change(cx.listener(move |this, is_on: &bool, _, cx| {
                            this.set_in_sheet(&id, json!(is_on), cx);
                        }))
                    })
                    .into_any_element(),
            )
            .into_any_element(),
            "choice" => row(div()
                .max_w(px(CONTROL_WIDTH + 40.))
                .child(
                    PopUpPicker::new(
                        id_of(element),
                        element.title.clone(),
                        element.options.iter().cloned(),
                        usize::try_from(element.selected).ok(),
                    )
                    .placeholder("None")
                    .disabled(!element.enabled || element.options.is_empty())
                    .on_change(cx.listener(
                        move |this, index: &usize, _, cx| {
                            this.set_in_sheet(&id, json!(index), cx);
                        },
                    )),
                )
                .into_any_element())
            .into_any_element(),
            "segments" if element.title.is_empty() => div()
                .p(px(8.))
                .child(Self::sheet_segments(element, cx))
                .into_any_element(),
            "segments" => row(div()
                .w(px(CONTROL_WIDTH))
                .child(Self::sheet_segments(element, cx))
                .into_any_element())
            .into_any_element(),
            "number" => row(
                Stepper::new(id_of(element), element.title.clone(), element.number)
                    .range(element.least..=element.most.max(element.least))
                    .step(element.step.max(1))
                    .unit(element.unit.clone())
                    .disabled(!element.enabled)
                    .on_change(cx.listener(move |this, number: &i64, _, cx| {
                        this.set_in_sheet(&id, json!(number), cx);
                    }))
                    .into_any_element(),
            )
            .into_any_element(),
            "field" if element.multiline => div()
                .flex()
                .flex_col()
                .gap(px(7.))
                .px(px(14.))
                .py(px(11.))
                .text_size(px(13.))
                .line_height(px(17.))
                .child(element.title.clone())
                .child(div().flex().flex_col().h(px(66.)).child(self.sheet_field(
                    element,
                    is_first_field,
                    cx,
                )))
                .into_any_element(),
            "field" => {
                let field = self.sheet_field(element, is_first_field, cx);
                row(Self::submitting(field, element, cx)
                    .w(px(CONTROL_WIDTH))
                    .into_any_element())
                .into_any_element()
            }
            "combo" => {
                let combo = self.sheet_combo(element, is_first_field, cx);
                row(Self::submitting(combo, element, cx)
                    .w(px(CONTROL_WIDTH))
                    .into_any_element())
                .into_any_element()
            }
            _ => div().into_any_element(),
        }
    }

    fn sheet_field(
        &self,
        element: &Element,
        is_first_field: &mut bool,
        cx: &Context<Self>,
    ) -> TextField {
        let id = element.id.clone();
        let title = [&element.title, &element.placeholder, &"Text".to_owned()]
            .into_iter()
            .find(|title| !title.is_empty())
            .cloned()
            .unwrap_or_default();
        TextField::new(id_of(element), title, element.value.clone())
            .placeholder(element.placeholder.clone())
            .disabled(!element.enabled)
            .secure(element.secure)
            .when(element.multiline, TextField::multiline)
            .when(std::mem::take(is_first_field), TextField::focused)
            .on_change(cx.listener(move |this, text: &SharedString, _, cx| {
                this.set_in_sheet(&id, json!(text), cx);
            }))
    }

    /// A field that also has a list of what is usually in it.
    fn sheet_combo(&self, element: &Element, is_first_field: &mut bool, cx: &Context<Self>) -> Div {
        let id = element.id.clone();
        let known = element
            .options
            .iter()
            .position(|option| *option == element.value);
        div()
            .flex()
            .items_center()
            .gap(px(7.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.sheet_field(element, is_first_field, cx)),
            )
            .when(
                element.options.iter().any(|option| !option.is_empty()),
                |place| {
                    place.child(
                        div().w(px(96.)).child(
                            PopUpPicker::new(
                                SharedString::from(format!("{id}/options")),
                                element.title.clone(),
                                element.options.iter().map(|option| {
                                    if option.is_empty() {
                                        "None".to_owned()
                                    } else {
                                        option.clone()
                                    }
                                }),
                                known,
                            )
                            .placeholder("Choose")
                            .on_change(cx.listener(
                                move |this, index: &usize, _, cx| {
                                    this.set_in_sheet(&id, json!(index), cx);
                                },
                            )),
                        ),
                    )
                },
            )
    }

    /// Lets the return key in a field press the main button, like in all dialogs.
    fn submitting(field: impl IntoElement, element: &Element, cx: &Context<Self>) -> Div {
        div()
            .flex_none()
            .child(field)
            .when(!element.multiline, |place| {
                place.capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "enter" {
                        this.answer_sheet(true);
                        cx.stop_propagation();
                    }
                }))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prompt(number: u64, text: &str) -> Prompt {
        serde_json::from_value(json!({
            "id": 1,
            "sheet": { "seq": number, "elements": [{ "kind": "card", "elements": [
                { "kind": "field", "id": "name", "value": text },
            ] }] },
        }))
        .expect("the prompt should be valid")
    }

    fn text(prompt: &Prompt) -> &str {
        &prompt
            .sheet
            .as_ref()
            .expect("there should be a sheet")
            .elements[0]
            .elements[0]
            .value
    }

    #[test]
    fn keeps_what_was_typed_until_prism_knows_it() {
        let mut state = SheetState {
            number: 2,
            pending: vec![Change {
                number: 2,
                control: "name".to_owned(),
                value: json!("ab"),
                row: None,
            }],
            ..SheetState::default()
        };
        let mut late = prompt(1, "a");
        state.update(None, &mut late);
        assert_eq!(text(&late), "ab");
        // Prism may also change it, such as by leaving out what isn't allowed.
        let mut current = prompt(2, "a_b");
        state.update(None, &mut current);
        assert_eq!(text(&current), "a_b");
        assert!(state.pending.is_empty());
    }
}

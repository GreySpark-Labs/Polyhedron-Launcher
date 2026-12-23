//! What the settings and the pages of an instance are made of: a list of sections on the left,
//! and cards or lists on the right, below a toolbar and above the actions for what is selected.

use crate::{
    backend::{Page, Row},
    icons::{self, icon},
    library::control_glass,
    theme,
    view::{Launcher, MenuPlace, OpenMenu, no_window_drag, picture},
};
use havasu_ui::{
    SidebarList, Symbol, SymbolView, WindowButtons,
    gpui::{
        AnyElement, ClickEvent, Div, FontWeight, Hsla, Modifiers, MouseButton, MouseDownEvent,
        Role, Stateful, WindowControlArea, linear_color_stop, linear_gradient,
    },
    prelude::*,
};

/// Something that can be done with the selected rows of a list.
pub(crate) struct RowAction {
    /// Its name in Prism's page.
    pub name: &'static str,
    pub title: &'static str,
}

const fn action(name: &'static str, title: &'static str) -> RowAction {
    RowAction { name, title }
}

/// What the bar for the selected rows has, most useful first. The last one removes them.
pub(crate) fn row_actions(page: &str) -> &'static [RowAction] {
    match page {
        "mods" | "coremods" | "nilmods" | "resourcepacks" | "texturepacks" | "shaderpacks"
        | "datapacks" => {
            const {
                &[
                    action("actionUpdateItem", "Update"),
                    action("actionChangeVersion", "Change version…"),
                    action("actionViewHomepage", "Website"),
                    action("actionRemoveItem", "Delete…"),
                ]
            }
        }
        "version" => {
            const {
                &[
                    action("actionChange_version", "Change version…"),
                    action("actionMove_up", "Move up"),
                    action("actionMove_down", "Move down"),
                    action("actionRemove", "Remove…"),
                ]
            }
        }
        "worlds" => {
            const {
                &[
                    action("actionJoin", "Play"),
                    action("actionRename", "Rename…"),
                    action("actionData_Packs", "Data packs…"),
                    action("actionRemove", "Delete…"),
                ]
            }
        }
        "servers" => {
            const {
                &[
                    action("actionJoin", "Play"),
                    action("actionMove_Up", "Move up"),
                    action("actionMove_Down", "Move down"),
                    action("actionRemove", "Remove…"),
                ]
            }
        }
        "screenshots" => {
            const {
                &[
                    action("open", "Open"),
                    action("actionCopy_Image", "Copy"),
                    action("actionUpload", "Upload…"),
                    action("actionDelete", "Delete…"),
                ]
            }
        }
        "accounts" => {
            const {
                &[
                    action("actionSetDefault", "Use as default"),
                    action("actionManageSkins", "Skins…"),
                    action("actionRefresh", "Refresh"),
                    action("actionRemove", "Remove…"),
                ]
            }
        }
        _ => &[],
    }
}

/// What is in the menu of the selected rows, after [`row_actions`].
fn more_row_actions(page: &str) -> &'static [RowAction] {
    match page {
        "mods" | "coremods" | "nilmods" | "resourcepacks" | "texturepacks" | "shaderpacks"
        | "datapacks" => {
            const {
                &[
                    action("actionEnableItem", "Turn on"),
                    action("actionDisableItem", "Turn off"),
                    action("actionResetItemMetadata", "Forget where it came from"),
                ]
            }
        }
        "version" => {
            const {
                &[
                    action("actionCustomize", "Customize"),
                    action("actionEdit", "Edit as JSON…"),
                    action("actionRevert", "Undo customization"),
                ]
            }
        }
        "worlds" => {
            const {
                &[
                    action("actionCopy", "Duplicate…"),
                    action("actionCopy_Seed", "Copy seed"),
                    action("actionReset_Icon", "Reset icon"),
                    action("actionMCEdit", "Open in MCEdit"),
                ]
            }
        }
        "screenshots" => const { &[action("actionCopy_File_s", "Copy file")] },
        "accounts" => {
            const {
                &[
                    action("actionMoveUp", "Move up"),
                    action("actionMoveDown", "Move down"),
                ]
            }
        }
        _ => &[],
    }
}

/// The icon of a section in the list on the left.
pub(crate) fn section_icon(symbol: Symbol) -> SymbolView {
    icon(symbol, 21.)
}

/// The list on the left of a page, without any items yet.
pub(crate) fn navigation(id: &'static str, selected: Option<usize>) -> SidebarList {
    SidebarList::new(id, selected.unwrap_or(usize::MAX)).symbol_color(theme::accent_icon())
}

/// The rounded surface that settings and short lists are on.
pub(crate) fn card(rows: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(14.))
        .overflow_hidden()
        .bg(theme::card())
        .children(rows.into_iter().enumerate().map(|(index, row)| {
            div()
                .when(index > 0, |place| {
                    place.child(div().ml(px(14.)).h(px(0.5)).bg(theme::card_line()))
                })
                .child(row)
        }))
}

/// The name of a card, above it.
pub(crate) fn heading(title: impl Into<SharedString>) -> Div {
    div()
        .px(px(14.))
        .pb(px(7.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::secondary_text())
        .child(title.into())
}

/// Less important text below a card.
pub(crate) fn note(text: impl Into<SharedString>) -> Div {
    div()
        .px(px(14.))
        .pt(px(7.))
        .text_size(px(11.5))
        .line_height(px(15.5))
        .text_color(theme::secondary_text())
        .child(text.into())
}

/// A row with a title on the left and something to change on the right.
pub(crate) fn labeled(
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    let detail = detail.into();
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .min_h(px(44.))
        .px(px(14.))
        .py(px(8.))
        .child(
            div()
                .flex_1()
                .min_w(px(120.))
                .text_size(px(13.))
                .line_height(px(17.))
                .child(title.into())
                .when(!detail.is_empty(), |label| {
                    label.child(
                        div()
                            .text_size(px(11.5))
                            .line_height(px(15.))
                            .text_color(theme::secondary_text())
                            .child(detail),
                    )
                }),
        )
        .child(div().flex().min_w_0().justify_end().child(control))
}

/// Takes the place of a list with nothing in it.
pub(crate) fn placeholder(symbol: Symbol, title: &str, detail: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .size_full()
        .gap(px(6.))
        .text_center()
        .child(icon(symbol, 44.).color(theme::text().opacity(0.25)))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_owned()),
        )
        .child(
            div()
                .max_w(px(320.))
                .text_size(px(12.5))
                .line_height(px(17.))
                .text_color(theme::secondary_text())
                .child(detail.to_owned()),
        )
}

/// A small label, such as the one that says where a mod came from.
pub(crate) fn badge(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex_none()
        .px(px(7.))
        .h(px(17.))
        .line_height(px(17.))
        .rounded_full()
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(color)
        .bg(color.opacity(0.14))
        .child(text.into())
}

/// The box of something that is on or off, among others.
pub(crate) fn checkbox(is_on: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.))
        .rounded(px(5.))
        .map(|place| {
            if is_on {
                place
                    .bg(theme::accent())
                    .child(icon(icons::CHECK, 14.).color(theme::on_accent()))
            } else {
                place
                    .border_1()
                    .border_color(theme::text().opacity(0.25))
                    .bg(theme::well())
            }
        })
}

/// A small button next to a setting.
pub(crate) fn small_button(
    id: impl Into<havasu_ui::gpui::ElementId>,
    title: impl Into<SharedString>,
) -> Button {
    Button::new(id, title)
        .button_style(ButtonStyle::Custom(control_glass()))
        .control_size(ControlSize::Large)
        .font(px(12.5), FontWeight::MEDIUM)
        .label_color(theme::text())
}

/// Moves the window when dragged, where there is nothing else.
pub(crate) fn window_drag_area(element: Stateful<Div>) -> Stateful<Div> {
    element
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count == 2 {
                #[cfg(target_os = "macos")]
                window.titlebar_double_click();
                #[cfg(any(target_os = "linux", target_os = "freebsd"))]
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
}

impl Launcher {
    /// Puts the parts of a page together. The content scrolls on its own, behind the toolbar.
    pub(crate) fn page_frame(
        &self,
        navigation: impl IntoElement,
        toolbar: Toolbar,
        content: impl IntoElement,
        bar: Option<AnyElement>,
        window: &Window,
    ) -> Div {
        div()
            .flex()
            .size_full()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w(theme::SIDEBAR_WIDTH)
                    .h_full()
                    .bg(theme::sidebar_background(
                        window.is_background_blur_supported(),
                    ))
                    .child(
                        window_drag_area(div().id("navigation-drag"))
                            .flex_none()
                            .w_full()
                            .h(Toolbar::HEIGHT),
                    )
                    .child(navigation),
            )
            .child(div().flex_none().w(px(0.5)).h_full().bg(theme::divider()))
            .child(
                Self::page_surface(
                    toolbar.window_buttons(!WindowButtons::ARE_LEADING),
                    content,
                    bar,
                )
                .flex_1()
                .min_w_0(),
            )
    }

    /// The part of a page that isn't the list of sections.
    pub(crate) fn page_surface(
        toolbar: Toolbar,
        content: impl IntoElement,
        bar: Option<AnyElement>,
    ) -> Div {
        let background = theme::library_background();
        let clear = Hsla::from(background).opacity(0.);
        div()
            .relative()
            .h_full()
            .bg(background)
            .child(content)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(62.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(background, 0.72),
                        linear_color_stop(clear, 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .px(px(8.))
                    .child(toolbar),
            )
            .children(bar.map(|bar| {
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(18.))
                    .flex()
                    .justify_center()
                    .child(bar)
            }))
    }

    /// The toolbar of a page.
    pub(crate) fn page_toolbar(title: impl Into<SharedString>) -> Toolbar {
        Toolbar::new("page-toolbar")
            .child(
                div()
                    .pl(px(16.))
                    .text_size(px(17.))
                    .font_weight(FontWeight::BOLD)
                    .whitespace_nowrap()
                    .child(title.into()),
            )
            .spacer()
    }

    /// The field that filters a page.
    pub(crate) fn search_field(
        &self,
        id: &'static str,
        placeholder: &'static str,
        query: &SharedString,
        on_change: impl Fn(&mut Self, SharedString, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        no_window_drag(div())
            .child(
                TextField::new(id, placeholder, query.clone())
                    .placeholder(placeholder)
                    .symbol(icons::SEARCH)
                    .capsule()
                    .on_change(cx.listener(move |this, query: &SharedString, _, cx| {
                        on_change(this, query.clone(), cx);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// One of Prism's lists. It is empty until Prism has sent it.
    pub(crate) fn page(&self, name: &str) -> &Page {
        static EMPTY: std::sync::LazyLock<Page> = std::sync::LazyLock::new(Page::default);
        self.pages.get(name).unwrap_or(&EMPTY)
    }

    /// Whether an action of a list can be used now.
    pub(crate) fn can_act(&self, page: &str, action: &str) -> bool {
        self.page(page)
            .actions
            .get(action)
            .is_some_and(|action| action.enabled)
    }

    /// Asks for a list, unless it is already here.
    pub(crate) fn open_page(&mut self, name: &str) {
        if !self.pages.contains_key(name) {
            self.backend.open_page(name);
        }
    }

    pub(crate) fn clear_selection(&mut self, page: &str, cx: &mut Context<Self>) {
        if let Some(list) = self.pages.get_mut(page)
            && !list.selection.is_empty()
        {
            list.selection.clear();
            self.backend.select_rows(page, &[]);
            cx.notify();
        }
    }

    /// Selects a row as lists usually do: alone, in addition to others, or all rows up to it.
    /// `visible` has the rows that are shown, because a filter may hide others.
    pub(crate) fn select_row(
        &mut self,
        page: &str,
        key: &str,
        modifiers: Modifiers,
        visible: &[String],
        cx: &mut Context<Self>,
    ) {
        let Some(list) = self.pages.get_mut(page) else {
            return;
        };
        list.is_settling |= list.selection.is_empty();
        let can_select_many = !matches!(page, "version" | "worlds" | "servers" | "accounts");
        let index = |key: &str| visible.iter().position(|row| row == key);
        if can_select_many && modifiers.secondary(cx) {
            if let Some(index) = list.selection.iter().position(|row| row == key) {
                list.selection.remove(index);
            } else {
                list.selection.push(key.to_owned());
            }
        } else if can_select_many
            && modifiers.shift
            && let Some(first) = list.selection.first().and_then(|key| index(key))
            && let Some(last) = index(key)
        {
            // The first one stays first, so that the range can be changed again.
            list.selection = if first <= last {
                visible[first..=last].to_vec()
            } else {
                visible[last..=first].iter().rev().cloned().collect()
            };
        } else {
            list.selection = vec![key.to_owned()];
        }
        self.backend.select_rows(page, &list.selection);
        cx.notify();
    }

    /// The switch of something that can be disabled.
    pub(crate) fn row_toggle(
        &self,
        page: &'static str,
        row: &Row,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let is_enabled = row.enabled?;
        let key = row.key.clone();
        Some(
            Toggle::new("enabled", row.name.clone(), is_enabled).on_change(cx.listener(
                move |this, is_on: &bool, _, cx| {
                    let action = match (page, is_on) {
                        ("version", _) => "toggle",
                        (_, true) => "actionEnableItem",
                        (_, false) => "actionDisableItem",
                    };
                    this.backend.act_on(page, action, &key);
                    // Prism renames the file, which takes a moment.
                    if let Some(row) = this
                        .pages
                        .get_mut(page)
                        .and_then(|list| list.rows.iter_mut().find(|row| row.key == key))
                    {
                        row.enabled = Some(*is_on);
                    }
                    cx.notify();
                },
            )),
        )
    }

    /// A row of a list, which can be selected.
    pub(crate) fn list_row(
        &self,
        page: &'static str,
        row: &Row,
        symbol: Symbol,
        visible: &std::rc::Rc<Vec<String>>,
        trailing: impl IntoElement,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let is_selected = self.page(page).selection.contains(&row.key);
        let is_off = row.enabled == Some(false);
        let subtitle = [&row.description, &row.address, &row.file]
            .into_iter()
            .find(|text| !text.is_empty())
            // The folder of a world usually has the same name.
            .filter(|text| **text != row.name)
            .cloned()
            .unwrap_or_default();
        let subtitle = if row.problems.is_empty() {
            subtitle
        } else {
            row.problems.replace('\n', " · ")
        };
        div()
            .id(SharedString::from(format!("{page}/{}", row.key)))
            .role(Role::ListItem)
            .aria_label(row.name.clone())
            .aria_selected(is_selected)
            .flex()
            .items_center()
            .gap(px(12.))
            .w_full()
            .h(px(52.))
            .px(px(10.))
            .rounded(px(12.))
            .when(is_selected, |element| {
                element.bg(Hsla::from(theme::accent()).opacity(0.2))
            })
            .when(!is_selected, |element| {
                element.hover(|element| element.bg(theme::text().opacity(0.045)))
            })
            .on_click({
                let (key, visible) = (row.key.clone(), visible.clone());
                cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.focus(window, cx);
                    this.select_row(page, &key, event.modifiers(), &visible, cx);
                    if event.click_count() == 2 && matches!(page, "worlds" | "servers") {
                        this.backend.act_on(page, "actionJoin", &key);
                    }
                })
            })
            .on_mouse_down(MouseButton::Right, {
                let (key, visible) = (row.key.clone(), visible.clone());
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    if !this.page(page).selection.contains(&key) {
                        this.select_row(page, &key, Modifiers::default(), &visible, cx);
                    }
                    this.menu = Some(OpenMenu::Rows(MenuPlace::Pointer(event.position), page));
                    cx.notify();
                })
            })
            .child(row_icon(&row.icon, symbol, px(36.), is_off))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(is_off, |text| text.opacity(0.5))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(row.name.clone()),
                            )
                            .when(!row.version.is_empty(), |title| {
                                title.child(
                                    div()
                                        .flex_none()
                                        .max_w(px(130.))
                                        .truncate()
                                        .text_size(px(11.5))
                                        .text_color(theme::secondary_text())
                                        .child(row.version.clone()),
                                )
                            })
                            .when(!row.problems.is_empty(), |title| {
                                title.child(icon(icons::WARNING, 16.).color(theme::warning()))
                            }),
                    )
                    .when(!subtitle.is_empty(), |text| {
                        text.child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(theme::secondary_text())
                                .child(subtitle),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .child(trailing),
            )
    }

    /// The glass bar with what can be done with the selected rows.
    pub(crate) fn selection_bar(
        &self,
        page: &'static str,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let list = self.page(page);
        let count = list.selection.len();
        if count == 0 {
            return None;
        }
        let actions = row_actions(page);
        let last = actions.len().saturating_sub(1);
        Some(
            div()
                .id("selection-bar")
                .flex()
                .items_center()
                .h(px(40.))
                .px(px(6.))
                .gap(px(1.))
                .child(
                    bar_button("clear", "Clear selection", theme::text(), true).map(|button| {
                        button
                            .child(icon(icons::CLOSE, 20.).color(theme::text().opacity(0.7)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.clear_selection(page, cx);
                            }))
                    }),
                )
                .when(count > 1, |bar| {
                    bar.child(
                        div()
                            .pr(px(8.))
                            .text_size(px(12.5))
                            .text_color(theme::sidebar_secondary_text())
                            .child(format!("{count} selected")),
                    )
                })
                .children(
                    actions
                        .iter()
                        .enumerate()
                        // Opening a file isn't one of Prism's actions, and always works.
                        .filter(|(_, action)| {
                            action.name == "open" || list.actions.contains_key(action.name)
                        })
                        .map(|(index, action)| {
                            // The ones that can't be used keep their place, so that the others do.
                            // Which ones these are is known a moment after something is selected.
                            // Until then, all of them look usable, and are: Prism selects first.
                            let is_enabled = action.name == "open"
                                || list.is_settling
                                || self.can_act(page, action.name);
                            let color = if index == last {
                                theme::destructive().into()
                            } else {
                                theme::text()
                            };
                            bar_button(action.name, action.title, color, is_enabled)
                                .child(action.title)
                                .when(is_enabled, |button| {
                                    button.on_click(cx.listener(
                                        move |this, _: &ClickEvent, _, _| {
                                            this.backend.act(page, action.name);
                                        },
                                    ))
                                })
                        }),
                )
                .when(!more_row_actions(page).is_empty(), |bar| {
                    bar.child(
                        bar_button("row-menu", "More", theme::text(), true)
                            .relative()
                            .child(self.anchor("row-menu"))
                            .child(icon(icons::MORE, 20.))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.menu =
                                    Some(OpenMenu::Rows(MenuPlace::Above("row-menu"), page));
                                cx.notify();
                            })),
                    )
                })
                .occlude()
                .glass_effect("selection-glass", Glass::regular(), GlassShape::Capsule)
                .into_any_element(),
        )
    }

    /// The items of the menu for the selected rows: each has a title, and Prism's action.
    pub(crate) fn row_menu(&self, page: &str) -> Vec<Option<(&'static str, &'static str, bool)>> {
        let entry = |action: &RowAction| {
            let can = action.name == "open" || self.can_act(page, action.name);
            Some((action.title, action.name, can))
        };
        let Some((remove, first)) = row_actions(page).split_last() else {
            return Vec::new();
        };
        let mut items: Vec<_> = first.iter().map(entry).collect();
        items.push(None);
        let more = more_row_actions(page);
        if !more.is_empty() {
            items.extend(more.iter().map(entry));
            items.push(None);
        }
        items.push(entry(remove));
        items
    }
}

fn bar_button(
    id: &'static str,
    title: &'static str,
    color: Hsla,
    is_enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(title)
        .flex()
        .items_center()
        .justify_center()
        .h(px(28.))
        .min_w(px(28.))
        .px(px(10.))
        .rounded_full()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(color)
        .map(|button| {
            if is_enabled {
                button
                    .hover(|button| button.bg(theme::text().opacity(0.1)))
                    .active(|button| button.opacity(0.6))
            } else {
                button.opacity(0.3)
            }
        })
}

/// The picture of a row, or a drawing if it has none.
pub(crate) fn row_icon(
    path: &str,
    symbol: Symbol,
    side: havasu_ui::gpui::Pixels,
    is_off: bool,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(side)
        .rounded(side * 0.22)
        .overflow_hidden()
        .when(is_off, |frame| frame.opacity(0.4))
        .map(|frame| {
            if path.is_empty() {
                frame
                    .bg(theme::text().opacity(0.07))
                    .child(icon(symbol, f32::from(side) * 0.6).color(theme::text().opacity(0.55)))
            } else {
                frame.child(picture(path, side, side))
            }
        })
}

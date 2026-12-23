//! The left part of the window: the instances, with the toolbar and the account on top of them.

use crate::{
    backend::{Group, Icon, Instance},
    icons::{self, icon},
    theme,
    view::{Launcher, MenuPlace, OpenMenu, instance_icon, no_window_drag, picture},
};
use havasu_ui::{
    Symbol, WindowButtons,
    gpui::{
        AnyElement, FontWeight, Hsla, MouseButton, MouseDownEvent, Pixels, Role, SharedString,
        linear_color_stop, linear_gradient,
    },
    prelude::*,
};

const MARGIN: Pixels = px(20.);
const CELL: Pixels = px(100.);

/// An instance that is being dragged to another group.
#[derive(Clone)]
struct DraggedInstance {
    id: String,
    name: SharedString,
    icon: Icon,
}

impl Render for DraggedInstance {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .w(CELL)
            .opacity(0.8)
            .text_size(px(13.))
            .text_color(theme::text())
            .child(instance_icon(&self.icon, px(40.)))
            .child(self.name.clone())
    }
}

impl Launcher {
    /// How many instances are next to each other.
    pub(crate) fn columns(window: &Window) -> usize {
        let width = window.viewport_size().width - theme::SIDEBAR_WIDTH - MARGIN * 2.;
        ((width / CELL) as usize).max(1)
    }

    /// Selects the instance that is this many places further.
    pub(crate) fn move_selection(&mut self, distance: isize, cx: &mut Context<Self>) {
        let ids: Vec<_> = self
            .visible_rows(usize::MAX)
            .into_iter()
            .flatten()
            .collect();
        let selected = ids.iter().position(|id| *id == self.state.selection.id);
        let target = selected.map_or(0, |index| index.saturating_add_signed(distance));
        if let Some(id) = ids.get(target) {
            self.select(id, cx);
        }
    }

    /// Selects the instance above or below, which may be in another group.
    pub(crate) fn move_selection_by_row(
        &mut self,
        distance: isize,
        columns: usize,
        cx: &mut Context<Self>,
    ) {
        let rows = self.visible_rows(columns);
        let selected = rows.iter().enumerate().find_map(|(row, ids)| {
            let column = ids.iter().position(|id| *id == self.state.selection.id)?;
            Some((row, column))
        });
        let id = match selected {
            None => rows.first().and_then(|row| row.first()),
            Some((row, column)) => row
                .checked_add_signed(distance)
                .and_then(|row| rows.get(row))
                .and_then(|row| row.get(column).or(row.last())),
        };
        if let Some(id) = id.cloned() {
            self.select(&id, cx);
        }
    }

    fn visible_rows(&self, columns: usize) -> Vec<Vec<String>> {
        self.state
            .groups
            .iter()
            .filter(|group| !group.collapsed)
            .flat_map(|group| group.instances.chunks(columns))
            .map(|row| row.iter().map(|instance| instance.id.clone()).collect())
            .collect()
    }

    pub(crate) fn library(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let background = theme::library_background();
        let clear = Hsla::from(background).opacity(0.);
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(background)
            .children((!self.state.cat.is_empty()).then(|| {
                div()
                    .absolute()
                    .right_0()
                    .bottom_0()
                    .w_full()
                    .h_full()
                    .flex()
                    .justify_end()
                    .items_end()
                    .opacity(self.state.cat_opacity)
                    .child(
                        havasu_ui::gpui::img(std::path::PathBuf::from(&self.state.cat))
                            .max_w_full()
                            .max_h(px(420.)),
                    )
            }))
            .child(
                div()
                    .id("instances")
                    .size_full()
                    .overflow_y_scroll()
                    .pt(px(66.7))
                    // Enough to scroll the last row out from behind the account.
                    .pb(px(130.))
                    .children(
                        self.state
                            .groups
                            .iter()
                            .enumerate()
                            .map(|(index, group)| self.group(index, group, cx)),
                    )
                    .when(self.state.groups.is_empty(), |list| {
                        list.child(
                            div()
                                .pt(px(180.))
                                .text_center()
                                .text_size(px(13.))
                                .text_color(theme::secondary_text())
                                .child("Add an instance to get started."),
                        )
                    }),
            )
            // Instances fade out behind the toolbar.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(60.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(background, 0.7),
                        linear_color_stop(clear, 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .child(self.toolbar(cx)),
            )
            .child(self.account(cx))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .bottom_0()
                    .w(px(0.5))
                    .bg(theme::divider()),
            )
    }

    fn group(&self, index: usize, group: &Group, cx: &Context<Self>) -> impl IntoElement + use<> {
        let name = group.name.clone();
        let title = if name.is_empty() {
            "Ungrouped".into()
        } else {
            SharedString::from(name.clone())
        };
        let header = div()
            .id("header")
            .role(Role::Button)
            .aria_label(title.clone())
            .aria_expanded(!group.collapsed)
            .flex()
            .items_center()
            .h(px(20.))
            .pl(px(15.))
            .pr(MARGIN)
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::secondary_text())
            .on_click({
                let name = name.clone();
                cx.listener(move |this, _, _, cx| this.toggle_group(&name, cx))
            })
            .on_mouse_down(MouseButton::Right, {
                let name = name.clone();
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.menu = Some(OpenMenu::Group(event.position, name.clone()));
                    cx.notify();
                })
            })
            .child(icon(
                if group.collapsed {
                    icons::DISCLOSURE_CLOSED
                } else {
                    icons::DISCLOSURE
                },
                24.,
            ))
            .child(div().flex_none().ml(px(3.5)).child(title))
            .child(div().flex_1().ml(px(9.5)).h(px(1.)).bg(theme::group_line()));

        div()
            .id(("group", index))
            .drag_over::<DraggedInstance>(|style, _, _, _| style.bg(theme::text().opacity(0.05)))
            .on_drop(cx.listener(move |this, dragged: &DraggedInstance, _, _| {
                this.backend.move_to_group(&dragged.id, &name);
            }))
            .pb(px(8.8))
            .child(header)
            .when(!group.collapsed, |element| {
                element.child(
                    div().flex().flex_wrap().px(MARGIN).children(
                        group
                            .instances
                            .iter()
                            .enumerate()
                            .map(|(index, instance)| self.instance(index, instance, cx)),
                    ),
                )
            })
    }

    fn instance(
        &self,
        index: usize,
        instance: &Instance,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_selected = instance.id == self.state.selection.id;
        let name = SharedString::from(instance.name.clone());
        let id = instance.id.clone();
        let badge = match (instance.running, instance.broken) {
            (true, _) => Some(theme::accent()),
            (_, true) => Some(theme::destructive()),
            _ => None,
        };
        div()
            .id(index)
            .role(Role::Button)
            .aria_label(name.clone())
            .flex()
            .flex_col()
            .items_center()
            .w(CELL)
            .pt(px(14.8))
            .on_mouse_down(MouseButton::Left, {
                let id = id.clone();
                cx.listener(move |this, _, window, cx| {
                    this.focus(window, cx);
                    this.select(&id, cx);
                })
            })
            .on_mouse_down(MouseButton::Right, {
                let id = id.clone();
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.select(&id, cx);
                    this.open_instance_menu(event.position, cx);
                })
            })
            .on_click({
                let id = id.clone();
                cx.listener(move |this, event: &havasu_ui::gpui::ClickEvent, _, cx| {
                    // Screen readers click without pressing the mouse.
                    this.select(&id, cx);
                    if event.click_count() == 2 {
                        this.backend.activate(&id);
                    }
                })
            })
            .on_drag(
                DraggedInstance {
                    id,
                    name: name.clone(),
                    icon: instance.icon.clone(),
                },
                |dragged, _, _, cx| cx.new(|_| dragged.clone()),
            )
            .child(
                div()
                    .relative()
                    .child(instance_icon(&instance.icon, px(40.)))
                    .children(badge.map(|color| {
                        div()
                            .absolute()
                            .right(px(-3.))
                            .bottom(px(-3.))
                            .size(px(12.))
                            .rounded_full()
                            .border_2()
                            .border_color(theme::library_background())
                            .bg(color)
                    })),
            )
            .child(
                div()
                    .mt(px(8.2))
                    .max_w_full()
                    .px(px(7.))
                    .py(px(3.))
                    .rounded(px(4.))
                    .text_size(px(13.))
                    .line_height(px(16.))
                    .text_center()
                    .line_clamp(3)
                    .when(is_selected, |label| {
                        label.bg(theme::accent()).text_color(theme::selected_text())
                    })
                    .child(name),
            )
    }

    fn toolbar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let click = |action: &'static str| {
            cx.listener(
                move |this: &mut Self, _: &havasu_ui::gpui::ClickEvent, _, _| {
                    this.backend.trigger(action);
                },
            )
        };
        Toolbar::new("toolbar")
            .window_buttons(false)
            // Elsewhere, the window's buttons are at the top of the sidebar.
            .when(WindowButtons::ARE_LEADING, |toolbar| {
                toolbar.child(div().w(px(78.)))
            })
            .child(
                self.round_button("news", "News", icons::NEWS, 24.)
                    .on_click(click("news")),
            )
            .spacer()
            .child(self.menu_button("help", "Help", icons::HELP, cx))
            .child(self.menu_button("folders", "Folders", icons::FOLDER, cx))
            .child(
                div()
                    .flex()
                    .h(px(36.))
                    .px(px(0.75))
                    .child(self.group_button(
                        "Settings",
                        icons::SLIDERS,
                        "actionSettings",
                        false,
                        cx,
                    ))
                    .child(self.group_button(
                        "Update",
                        icons::UPDATE,
                        "actionCheckUpdate",
                        false,
                        cx,
                    ))
                    .child(self.group_button(
                        "Meow",
                        icons::CAT,
                        "actionCAT",
                        !self.state.cat.is_empty(),
                        cx,
                    ))
                    .glass_effect("group", control_glass(), GlassShape::Capsule),
            )
            .child(
                self.round_button("add", "Add instance", icons::ADD, 24.)
                    .button_style(ButtonStyle::Custom(accent_glass()))
                    .label_color(theme::on_accent())
                    .on_click(click("actionAddInstance")),
            )
    }

    /// A round toolbar button.
    pub(crate) fn round_button(
        &self,
        id: &'static str,
        title: &'static str,
        symbol: Symbol,
        size: f32,
    ) -> Button {
        Button::icon(id, title, symbol)
            .symbol_font(px(size * 0.8), FontWeight::NORMAL)
            .frame(px(36.), px(36.))
            .border_shape(ButtonBorderShape::Circle)
            .button_style(ButtonStyle::Custom(control_glass()))
            .label_color(theme::text())
    }

    /// A toolbar button with a chevron, which opens one of Prism's menus.
    fn menu_button(
        &self,
        name: &'static str,
        title: &'static str,
        symbol: Symbol,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        no_window_drag(
            div()
                .id(name)
                .role(Role::Button)
                .aria_label(title)
                .relative()
                .w(px(46.))
                .h(px(36.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_menu(name, MenuPlace::Below(name), cx);
                }))
                .child(self.anchor(name))
                .child(
                    div()
                        .absolute()
                        .left(px(4.5))
                        .top(px(6.))
                        .child(icon(symbol, 24.)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(23.))
                        .top(px(6.))
                        .child(icon(icons::CHEVRON_DOWN, 24.)),
                ),
        )
        .glass_effect((name, 0usize), control_glass(), GlassShape::Capsule)
    }

    /// One of the buttons that share a piece of glass.
    fn group_button(
        &self,
        title: &'static str,
        symbol: Symbol,
        action: &'static str,
        is_on: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let is_enabled = self.can(action);
        no_window_drag(
            div()
                .id(title)
                .role(Role::Button)
                .aria_label(title)
                .flex()
                .items_center()
                .justify_center()
                .w(px(36.5))
                .h_full()
                .when(is_enabled, |button| {
                    button.on_click(cx.listener(move |this, _, _, _| this.backend.trigger(action)))
                })
                .when(!is_enabled, |button| button.opacity(0.35))
                .child(icon(symbol, 24.).color(if is_on {
                    theme::accent_icon().into()
                } else {
                    theme::text()
                })),
        )
        .into_any_element()
    }

    fn account(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let account = &self.state.account;
        let has_account = !account.name.is_empty();
        let width = px(69.);
        let radius = px(14.);
        let height = GlassShape::hexagon_height(width, radius);
        let portrait = div()
            .relative()
            .w(width)
            .h(height)
            .when(account.portrait.is_empty(), |hexagon| {
                hexagon.child(
                    div()
                        .absolute()
                        .top(px(14.))
                        .left(px(16.))
                        .opacity(0.6)
                        .child(icon(icons::PERSON, 37.)),
                )
            })
            .glass_effect(
                "hexagon",
                Glass::regular().tint(theme::portrait()),
                GlassShape::Hexagon(radius),
            );
        let title = if has_account {
            SharedString::from(account.name.clone())
        } else {
            "Accounts".into()
        };
        div()
            .absolute()
            .left(px(27.2))
            .bottom(px(25.))
            .flex()
            .flex_col()
            .items_center()
            .child(portrait)
            .when(!account.portrait.is_empty(), |column| {
                // The head sticks out of the hexagon. The rest was cut to its shape.
                column.child(div().absolute().bottom(px(16.4)).child(picture(
                    &account.portrait,
                    width,
                    px(86.),
                )))
            })
            .child(
                div().mt(px(-11.1)).child(
                    div()
                        .id("accounts")
                        .role(Role::Button)
                        .aria_label("Accounts")
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(27.5))
                        .min_w(px(76.))
                        .pl(px(11.5))
                        .pr(px(2.))
                        .text_size(px(13.6))
                        .font_weight(FontWeight::MEDIUM)
                        .whitespace_nowrap()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_menu("accounts", MenuPlace::Above("accounts"), cx);
                        }))
                        .child(self.anchor("accounts"))
                        .child(title)
                        .child(icon(icons::ACCOUNT_CHEVRON, 16.5).color(theme::text().opacity(0.6)))
                        .glass_effect("name", control_glass(), GlassShape::Capsule),
                ),
            )
    }
}

/// The glass of buttons that aren't the most important one.
pub(crate) fn control_glass() -> Glass {
    Glass::regular().interactive()
}

/// The glass of the buttons that are.
pub(crate) fn accent_glass() -> Glass {
    Glass::regular().tint(theme::accent()).interactive()
}

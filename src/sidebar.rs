//! The right part of the window: the selected instance and what can be done with it.

use crate::{
    icons::{self, icon},
    library::accent_glass,
    theme,
    view::{Launcher, MenuPlace, instance_icon},
};
use havasu_ui::{
    Symbol, WindowButtons,
    gpui::{FontWeight, MouseButton, Rgba, SharedString, WindowControlArea},
    prelude::*,
};

impl Launcher {
    pub(crate) fn sidebar(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let selection = &self.state.selection;
        let is_shown = !selection.name.is_empty();
        div()
            .relative()
            .flex_none()
            .w(theme::SIDEBAR_WIDTH)
            .h_full()
            .bg(theme::sidebar_background(
                window.is_background_blur_supported(),
            ))
            // The window can be moved by the empty space above the icon.
            .child(
                div()
                    .id("sidebar-drag")
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(52.))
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
                    }),
            )
            .when(!WindowButtons::ARE_LEADING, |sidebar| {
                sidebar.child(
                    div()
                        .absolute()
                        .top(px(12.))
                        .right(px(12.))
                        .child(WindowButtons::new()),
                )
            })
            .when(is_shown, |sidebar| {
                sidebar
                    .child(
                        div()
                            .absolute()
                            .top(px(59.8))
                            .left(px(60.))
                            .child(instance_icon(&selection.icon, px(80.))),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(156.))
                            .left(px(12.))
                            .right(px(12.))
                            .text_center()
                            .text_size(px(21.))
                            .line_height(px(26.))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(SharedString::from(selection.name.clone())),
                    )
                    .child(self.launch_controls(cx))
                    .child(self.instance_actions(cx))
                    .child(self.details())
            })
    }

    fn launch_controls(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let is_running = self.state.selection.running;
        let can_launch = !is_running && self.can("actionLaunchInstance");
        div()
            .absolute()
            .top(px(199.3))
            .left(px(20.))
            .right(px(20.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div().relative().child(self.anchor("more")).child(
                    self.round_button("more", "More", icons::MORE, 24.)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_menu("more", MenuPlace::Below("more"), cx);
                        })),
                ),
            )
            .child(
                div()
                    .relative()
                    .child(self.play_button(is_running, can_launch, cx))
                    .when(can_launch, |play| play.child(self.launch_options(cx))),
            )
            .child(
                self.round_button("edit", "Edit", icons::EDIT, 24.)
                    .disabled(!self.can("actionEditInstance"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_page("", cx);
                    })),
            )
    }

    /// Launches the instance, or stops it if it is running.
    fn play_button(
        &self,
        is_running: bool,
        can_launch: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let width = px(63.);
        let radius = px(11.);
        let can_stop = is_running && self.can("actionKillInstance");
        let (title, action, glass) = if is_running {
            (
                "Stop",
                "actionKillInstance",
                Glass::regular()
                    .tint(theme::destructive_fill())
                    .interactive(),
            )
        } else {
            ("Launch", "actionLaunchInstance", accent_glass())
        };
        let symbol = if is_running {
            div()
                .left(px(20.))
                .top(px(23.5))
                .child(icon(icons::STOP, 23.).color(rgb(0x4d0008)))
        } else {
            div()
                .left(px(20.5))
                .top(px(22.3))
                .child(icon(icons::PLAY, 23.5).color(theme::on_accent()))
        };
        let button = div()
            .id("play")
            .role(havasu_ui::gpui::Role::Button)
            .aria_label(title)
            .relative()
            .w(width)
            .h(GlassShape::hexagon_height(width, radius))
            .when(can_launch || can_stop, |button| {
                button.on_click(cx.listener(move |this, _, _, _| this.backend.trigger(action)))
            })
            .child(symbol.absolute())
            .glass_effect("play-glass", glass, GlassShape::Hexagon(radius))
            // The button with the other ways to launch is always on top of it.
            .rises(false);
        div()
            .when(!can_launch && !can_stop, |play| play.opacity(0.4))
            .child(button)
    }

    /// Opens the other ways to launch, from the lower right corner of the play button.
    fn launch_options(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .absolute()
            .right(px(-7.))
            .bottom(px(1.))
            .child(self.anchor("launch"))
            .child(
                self.round_button("launch-options", "Launch options", icons::CHEVRON_DOWN, 20.)
                    .frame(px(25.), px(25.))
                    .button_style(ButtonStyle::Custom(
                        Glass::regular().tint(theme::covering()).interactive(),
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_menu("launch", MenuPlace::Below("launch"), cx);
                    })),
            )
    }

    /// What is needed most often. The rest is in the menu.
    fn instance_actions(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let color = theme::accent_icon();
        let actions = [
            ("Worlds", icons::WORLDS, color, "worlds"),
            ("Screenshots", icons::SCREENSHOTS, color, "screenshots"),
            (
                "Folder",
                icons::INSTANCE_FOLDER,
                color,
                "actionViewSelectedInstFolder",
            ),
            ("Duplicate", icons::DUPLICATE, color, "actionCopyInstance"),
            (
                "Delete",
                icons::TRASH,
                theme::destructive(),
                "actionDeleteInstance",
            ),
        ];
        div()
            .absolute()
            .top(px(306.7))
            .left(px(3.))
            .right(px(3.))
            .flex()
            .flex_wrap()
            .items_start()
            .justify_center()
            .gap_y(px(13.))
            .children(actions.map(|(title, symbol, color, action)| {
                self.instance_action(title, symbol, color, action, cx)
            }))
    }

    fn instance_action(
        &self,
        title: &'static str,
        symbol: Symbol,
        color: Rgba,
        action: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        // The others open a window instead.
        let is_prisms = action.starts_with("action");
        let is_enabled = self.can(if is_prisms {
            action
        } else {
            "actionEditInstance"
        });
        div()
            .id(title)
            .role(havasu_ui::gpui::Role::Button)
            .aria_label(title)
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .w(px(if title == "Screenshots" { 72. } else { 60. }))
            .whitespace_nowrap()
            .text_size(px(11.))
            .line_height(px(13.9))
            .text_center()
            .text_color(theme::sidebar_secondary_text())
            .when(!is_enabled, |button| button.opacity(0.35))
            .when(is_enabled, |button| {
                button
                    .hover(|button| button.text_color(theme::text()))
                    .active(|button| button.opacity(0.6))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if is_prisms {
                            this.backend.trigger(action);
                        } else {
                            this.show_page(action, cx);
                        }
                    }))
            })
            .child(icon(symbol, 24.).color(color))
            .child(div().mt(px(6.2)).child(title))
    }

    fn details(&self) -> impl IntoElement + use<> {
        let selection = &self.state.selection;
        let total = &self.state.total_playtime;
        // This is what Prism has in its status bar, which can be turned off.
        let is_hidden = self
            .state
            .menu("view")
            .iter()
            .any(|item| item.id == "actionToggleStatusBar" && !item.checked);
        div()
            .when(is_hidden, |details| details.hidden())
            .absolute()
            .right(px(20.))
            .bottom(px(19.8))
            .flex()
            .flex_col()
            .items_end()
            .text_size(px(11.9))
            .line_height(px(18.05))
            .text_color(theme::sidebar_details_text())
            .child(
                div()
                    .text_color(theme::text().opacity(0.88))
                    .child(SharedString::from(selection.version.clone())),
            )
            .children(selection.details.iter().cloned().map(SharedString::from))
            .when(!total.is_empty(), |details| {
                details.child(SharedString::from(total.clone()))
            })
    }
}

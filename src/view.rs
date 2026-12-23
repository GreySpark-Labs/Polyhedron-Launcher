//! What a window shows: what it knows, and how its parts fit together.

use crate::{
    backend::{Backend, Icon, Page, Preferences, State},
    browse::Browser,
    desktop,
    editor::InstanceScreen,
    menu_bar::{SelectDown, SelectLeft, SelectRight, SelectUp},
    preferences::SettingsScreen,
    prompt::OpenPrompt,
    theme,
    windows::Windows,
};
use havasu_ui::{
    gpui::{
        AnyElement, Bounds, ExternalPaths, FocusHandle, Focusable, KeyDownEvent, MouseButton,
        Pixels, Point, WeakEntity, canvas,
    },
    prelude::*,
};
use serde_json::json;
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc, time::Duration};

/// Where a menu opens.
#[derive(Clone, Copy)]
pub enum MenuPlace {
    Pointer(Point<Pixels>),
    Below(&'static str),
    Above(&'static str),
}

pub(crate) enum OpenMenu {
    /// One of Prism's menus, by its name in the [`State`].
    Prism(MenuPlace, &'static str),
    /// The menu of a group.
    Group(Point<Pixels>, String),
    /// What can be done with the selected rows of a list.
    Rows(MenuPlace, &'static str),
    /// Actions of a list. Those without a name separate the others.
    Page(MenuPlace, &'static str, &'static [&'static str]),
}

/// What the window shows.
pub(crate) enum Screen {
    /// All instances.
    Library,
    Settings(SettingsScreen),
    Instance(Box<InstanceScreen>),
}

pub struct Launcher {
    pub(crate) backend: Backend,
    pub(crate) state: State,
    pub(crate) screen: Screen,
    /// What a window to download something or to add an instance shows instead.
    pub(crate) browser: Option<Box<Browser>>,
    pub(crate) prompt: Option<OpenPrompt>,
    pub(crate) preferences: Preferences,
    /// Prism's lists that are open, by the names of its pages.
    pub(crate) pages: HashMap<String, Page>,
    /// The windows that this one is among.
    pub(crate) windows: Option<WeakEntity<Windows>>,
    /// Whether something in another window has to be answered first.
    is_blocked: bool,
    title: SharedString,
    /// The instance that Prism said is selected. Ours is ahead of it for a moment.
    selected: String,
    /// Where the menu of an instance goes once Prism has selected it.
    waiting_menu: Option<Point<Pixels>>,
    pub(crate) menu: Option<OpenMenu>,
    /// Where the buttons that open menus are.
    buttons: Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>,
    focus: FocusHandle,
}

impl Launcher {
    pub fn new(backend: Backend, cx: &mut Context<Self>) -> Self {
        Self {
            backend,
            state: State::default(),
            screen: Screen::Library,
            browser: None,
            prompt: None,
            preferences: Preferences::default(),
            pages: HashMap::new(),
            windows: None,
            is_blocked: false,
            title: SharedString::default(),
            selected: String::new(),
            waiting_menu: None,
            menu: None,
            buttons: Rc::default(),
            focus: cx.focus_handle(),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    pub fn window_opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus(window, cx);
        self.send_bounds(window);
        cx.observe_window_bounds(window, |this, window, _| this.send_bounds(window))
            .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.send_bounds(window);
                let id = cx.entity_id();
                this.with_windows(cx, move |windows, _| windows.activated(id));
            }
        })
        .detach();
        let launcher = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            launcher
                .update(cx, |launcher, cx| launcher.close_window(window, cx))
                .is_err()
        });
    }

    /// Does something with all windows, once this one isn't busy anymore.
    pub(crate) fn with_windows(
        &self,
        cx: &mut Context<Self>,
        action: impl FnOnce(&mut Windows, &mut Context<Windows>) + 'static,
    ) {
        if let Some(windows) = self.windows.clone() {
            cx.defer(move |cx| _ = windows.update(cx, action));
        }
    }

    /// Opens the window with a page of the selected instance.
    pub(crate) fn show_page(&self, page: &'static str, cx: &mut Context<Self>) {
        let id = self.state.selection.id.clone();
        self.with_windows(cx, move |windows, cx| windows.show_instance(&id, page, cx));
    }

    fn send_bounds(&mut self, window: &Window) {
        // Prism's own dialogs open over the window in front.
        if window.is_window_active()
            && let Some((x, y, width, height)) = desktop::window_bounds(window)
        {
            self.backend.set_bounds(x, y, width, height);
        }
    }

    pub fn set_state(&mut self, mut state: State, cx: &mut Context<Self>) {
        self.selected.clone_from(&state.selection.id);
        if let Screen::Instance(screen) = &self.screen
            && screen.id != state.selection.id
        {
            // What can be done with another instance says nothing about the one that is here.
            state.selection = std::mem::take(&mut self.state.selection);
            state.actions = std::mem::take(&mut self.state.actions);
            state.menus = std::mem::take(&mut self.state.menus);
        }
        self.state = state;
        if let Some(position) = self.waiting_menu.take() {
            self.open_menu("instance", MenuPlace::Pointer(position), cx);
        }
        cx.notify();
    }

    /// Another window has something that has to be answered first.
    pub(crate) fn set_blocked(&mut self, is_blocked: bool, cx: &mut Context<Self>) {
        if self.is_blocked != is_blocked {
            self.is_blocked = is_blocked;
            self.menu = None;
            cx.notify();
        }
    }

    pub fn set_preferences(&mut self, preferences: Preferences, cx: &mut Context<Self>) {
        self.preferences = preferences;
        cx.notify();
    }

    pub fn set_page(&mut self, name: String, page: Page, cx: &mut Context<Self>) {
        // It may arrive after it was closed.
        if !matches!(self.screen, Screen::Library) {
            self.pages.insert(name, page);
            cx.notify();
        }
    }

    /// Closes the window, unless something has to be answered first.
    pub(crate) fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_blocked {
            self.with_windows(cx, |windows, cx| _ = windows.raise_prompt(cx));
        } else if self.prompt.is_some() {
            self.answer_prompt(false, cx);
        } else if self.browser.is_some() {
            // Prism's dialog closes first, and may ask whether to give up what was chosen.
            self.backend.browse("cancel", json!({}));
        } else {
            self.save_and_close(window, cx);
        }
    }

    /// Closes the window. Text fields save when they lose the focus, which has to happen before.
    pub(crate) fn save_and_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window
            .focused(cx)
            .is_none_or(|focused| focused == self.focus)
        {
            window.remove_window();
            return;
        }
        self.focus(window, cx);
        // The next frame is what tells the text field, and this comes before it is drawn.
        window.on_next_frame(|window, _| {
            window.refresh();
            window.on_next_frame(|window, _| window.remove_window());
        });
        cx.notify();
        // There are no frames while something covers the window.
        cx.spawn_in(window, async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            _ = cx.update(|window, _| window.remove_window());
        })
        .detach();
    }

    /// Returns from a project to the list, or closes the window for downloads.
    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Text fields save when they lose the focus, which has to be before the page closes.
        self.focus(window, cx);
        cx.on_next_frame(window, |this, _, cx| {
            this.leave_browser(cx);
        });
        cx.notify();
    }

    /// Tells Prism that what was shown isn't needed anymore.
    pub(crate) fn leave_screen(&mut self) {
        match self.screen {
            Screen::Library => return,
            Screen::Settings(_) => self.backend.close_global_pages(),
            Screen::Instance(_) => self.backend.close_instance(),
        }
        self.backend.watch_settings(false);
        self.pages.clear();
        self.menu = None;
        self.screen = Screen::Library;
    }

    pub fn window_closed(&mut self) {
        self.menu = None;
        self.prompt = None;
        self.drop_browser();
        self.leave_screen();
    }

    /// Opens one of Prism's menus.
    pub fn open_menu(&mut self, name: &'static str, place: MenuPlace, cx: &mut Context<Self>) {
        self.menu = Some(OpenMenu::Prism(place, name));
        cx.notify();
    }

    /// Opens the menu of an instance that was just selected, once Prism knows which one it is.
    pub(crate) fn open_instance_menu(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.selected == self.state.selection.id {
            self.open_menu("instance", MenuPlace::Pointer(position), cx);
        } else {
            self.waiting_menu = Some(position);
        }
    }

    /// Whether Prism would let this action be used.
    pub(crate) fn can(&self, action: &str) -> bool {
        self.state.can(action)
    }

    pub(crate) fn select(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.state.selection.id != id {
            // Prism's answer is what fills the sidebar. This only moves the highlight right away.
            self.state.selection.id = id.to_owned();
            self.backend.select(id);
            cx.notify();
        }
    }

    pub(crate) fn toggle_group(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(group) = self
            .state
            .groups
            .iter_mut()
            .find(|group| group.name == name)
        {
            group.collapsed = !group.collapsed;
            self.backend.set_collapsed(name, group.collapsed);
            cx.notify();
        }
    }

    /// Remembers where a button is, so that a menu can open next to it.
    pub(crate) fn anchor(&self, name: &'static str) -> impl IntoElement + use<> {
        let buttons = self.buttons.clone();
        canvas(
            move |bounds, _, _| _ = buttons.borrow_mut().insert(name, bounds),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    fn button(&self, name: &str) -> Bounds<Pixels> {
        self.buttons.borrow().get(name).copied().unwrap_or_default()
    }

    fn menu_at(&self, place: MenuPlace) -> Menu {
        match place {
            MenuPlace::Pointer(position) => Menu::at("menu", position),
            MenuPlace::Below(button) => Menu::below("menu", self.button(button)),
            MenuPlace::Above(button) => Menu::above("menu", self.button(button)),
        }
    }

    /// Does something with a list when an item of a menu is chosen.
    fn act(
        &self,
        page: &'static str,
        action: &'static str,
        cx: &Context<Self>,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let launcher = cx.entity();
        move |_, cx| launcher.update(cx, |this, _| this.backend.act(page, action))
    }

    fn render_menu(&self, cx: &Context<Self>) -> Option<Menu> {
        let menu = match self.menu.as_ref()? {
            OpenMenu::Rows(place, page) => self.row_menu(page).into_iter().fold(
                self.menu_at(*place),
                |menu, item| match item {
                    None => menu.separator(),
                    Some((title, action, is_enabled)) => {
                        menu.item(title, false, is_enabled.then(|| self.act(page, action, cx)))
                    }
                },
            ),
            OpenMenu::Page(place, page, actions) => {
                let known = &self.page(page).actions;
                actions.iter().fold(self.menu_at(*place), |menu, action| {
                    match known.get(*action) {
                        None if action.is_empty() => menu.separator(),
                        // Not every version of the game has all of them.
                        None => menu,
                        Some(known) => menu.item(
                            known.title.clone(),
                            false,
                            known.enabled.then(|| self.act(page, action, cx)),
                        ),
                    }
                })
            }
            OpenMenu::Prism(place, name) => {
                let place = *place;
                self.state
                    .menu(name)
                    .iter()
                    .fold(self.menu_at(place), |menu, item| {
                        let Some(title) = &item.title else {
                            return menu.separator();
                        };
                        let (id, launcher) = (item.id.clone(), cx.entity());
                        // This one has a menu of its own, which takes the place of this one.
                        let is_export = !item.items.is_empty();
                        let choose = move |_: &mut Window, cx: &mut App| {
                            launcher.update(cx, |this, cx| {
                                if is_export {
                                    this.open_menu("export", place, cx);
                                } else {
                                    this.backend.choose_menu_item(&id);
                                }
                            });
                        };
                        menu.item(title.clone(), item.checked, item.enabled.then_some(choose))
                    })
            }
            OpenMenu::Group(position, group) => {
                let action = |action: &'static str| {
                    let (group, launcher) = (group.clone(), cx.entity());
                    Some(move |_: &mut Window, cx: &mut App| {
                        launcher.update(cx, |this, _| {
                            this.backend.trigger_for_group(action, &group);
                        });
                    })
                };
                Menu::at("menu", *position)
                    .item("Add instance…", false, action("actionAddInstance"))
                    .when(!group.is_empty(), |menu| {
                        menu.separator()
                            .item("Rename group…", false, action("renameGroup"))
                            .item("Delete group…", false, action("deleteGroup"))
                    })
            }
        };
        let launcher = cx.entity();
        Some(menu.on_dismiss(move |window, cx| {
            launcher.update(cx, |this, cx| {
                this.menu = None;
                this.focus.focus(window, cx);
                cx.notify();
            });
        }))
    }

    /// What the system calls the window, such as in the Window menu.
    fn window_title(&self) -> SharedString {
        if let Some(browser) = &self.browser {
            return browser.window_title();
        }
        match &self.screen {
            Screen::Library => "Polyhedron Launcher".into(),
            Screen::Settings(_) => "Settings".into(),
            Screen::Instance(screen) => screen.window_title(),
        }
    }
}

impl Focusable for Launcher {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::prepare(window, cx);
        // What had the focus may be on a page that was closed since.
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }
        let columns = Self::columns(window);
        let has_prompt = self.prompt.is_some();
        // What is below a sheet must not hear what is typed into it.
        let is_new_sheet = self.has_sheet()
            && self
                .prompt
                .as_mut()
                .is_some_and(|open| !std::mem::replace(&mut open.sheet.has_focus, true));
        // Only these have something to type into.
        let can_type = self.is_choosing() || self.has_sheet() && !is_new_sheet;
        if (has_prompt && !can_type || self.is_blocked) && !self.focus.is_focused(window) {
            self.focus.focus(window, cx);
        }
        let is_library = matches!(self.screen, Screen::Library)
            && self.browser.is_none()
            && !has_prompt
            && !self.is_blocked;
        let title = self.window_title();
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        div()
            .id("launcher")
            // Its keys delete and launch instances, which must not happen while typing.
            .key_context(if is_library { "Library" } else { "Page" })
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" if has_prompt => this.answer_prompt(false, cx),
                    "enter" if has_prompt => this.answer_prompt(true, cx),
                    "escape" if this.browser.is_some() => this.go_back(window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                this.move_selection(-1, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                this.move_selection(1, cx);
            }))
            .on_action(cx.listener(move |this, _: &SelectUp, _, cx| {
                this.move_selection_by_row(-1, columns, cx);
            }))
            .on_action(cx.listener(move |this, _: &SelectDown, _, cx| {
                this.move_selection_by_row(1, columns, cx);
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, _| {
                if this.prompt.is_some() {
                    this.drop_into_sheet(paths.paths());
                } else if this.takes_modpacks()
                    && let Some(path) = paths.paths().first()
                {
                    this.backend.browse("page", json!({ "text": "import" }));
                    this.backend.browse("path", json!({ "text": path }));
                } else {
                    this.backend.import(paths.paths());
                }
            }))
            .relative()
            .flex()
            .size_full()
            .text_color(theme::text())
            .map(|root| match (&self.browser, &self.screen) {
                (Some(browser), _) => root.child(self.browser_screen(browser, window, cx)),
                (None, Screen::Library) => {
                    root.child(self.library(cx)).child(self.sidebar(window, cx))
                }
                (None, Screen::Settings(screen)) => {
                    root.child(self.settings_screen(screen, window, cx))
                }
                (None, Screen::Instance(screen)) => {
                    root.child(self.instance_screen(screen, window, cx))
                }
            })
            .children(self.render_menu(cx))
            .children(self.render_prompt(window, cx))
            .when(self.is_blocked, |root| {
                root.child(
                    div()
                        .id("blocked")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(havasu_ui::gpui::black().opacity(0.25))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.with_windows(cx, |windows, cx| _ = windows.raise_prompt(cx));
                            }),
                        ),
                )
            })
    }
}

/// The icon of an instance.
pub(crate) fn instance_icon(icon: &Icon, side: Pixels) -> impl IntoElement + use<> {
    let margin = if icon.has_margin { side * 0.1 } else { px(0.) };
    let size = side + margin * 2.;
    div().flex_none().relative().size(side).child(
        div()
            .absolute()
            .top(-margin)
            .left(-margin)
            .child(picture(&icon.path, size, size)),
    )
}

/// A picture that Prism saved.
pub(crate) fn picture(path: &str, width: Pixels, height: Pixels) -> AnyElement {
    let frame = div().flex_none().w(width).h(height);
    if path.is_empty() {
        return frame.into_any_element();
    }
    frame
        .child(havasu_ui::gpui::img(PathBuf::from(path)).w(width).h(height))
        .into_any_element()
}

/// Something that is clicked rather than dragged with the window.
pub(crate) fn no_window_drag<E: InteractiveElement>(element: E) -> E {
    element.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

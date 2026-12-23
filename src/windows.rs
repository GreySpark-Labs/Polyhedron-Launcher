//! The windows: which ones are open, and which of them hears about what Prism says.

use crate::{
    backend::{Backend, Event, Preferences, State},
    desktop,
    look::Look,
    menu_bar::{self, ChooseAccount, LaunchInstance, Prism, SetAppearance, ShowPage},
    view::Launcher,
};
use havasu_ui::{
    Backdrop, WindowFrame,
    gpui::{AppContext as _, Entity, EntityId, WindowHandle, WindowId},
    prelude::*,
};
use serde_json::json;

/// What a window is for. There is only one of each.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Kind {
    /// All instances.
    Library,
    Settings,
    /// An instance that is being edited.
    Instance(String),
    /// The worlds and servers of an instance.
    Worlds(String),
    Screenshots(String),
    /// Where something is downloaded, or an instance is added.
    Browser,
}

impl Kind {
    /// The instance that the window is about.
    fn instance(&self) -> Option<&str> {
        match self {
            Self::Instance(id) | Self::Worlds(id) | Self::Screenshots(id) => Some(id),
            _ => None,
        }
    }

    /// The window for a page of an instance, by Prism's name of the page.
    fn for_page(id: &str, page: &str) -> Self {
        match page {
            "worlds" | "servers" => Self::Worlds(id.to_owned()),
            "screenshots" => Self::Screenshots(id.to_owned()),
            _ => Self::Instance(id.to_owned()),
        }
    }

    /// The window, without its content.
    #[must_use]
    pub fn window(&self) -> GlassWindow {
        let (title, width, height) = match self {
            Self::Library => ("Polyhedron Launcher", 840., 640.),
            Self::Settings => ("Settings", 800., 620.),
            Self::Instance(_) => ("Edit", 840., 640.),
            Self::Worlds(_) => ("Worlds & Servers", 760., 580.),
            Self::Screenshots(_) => ("Screenshots", 820., 620.),
            Self::Browser => ("Downloads", 920., 680.),
        };
        GlassWindow::new(title)
            .app_id("polyhedron-launcher")
            .size(width, height)
            .min_size(660., 560.)
            .backdrop(Backdrop::Blurred)
            // The two halves of the window have backgrounds of their own.
            .tint(hsla(0., 0., 0., 0.))
            .traffic_light_position(px(18.), px(18.75))
    }
}

struct OpenWindow {
    kind: Kind,
    launcher: Entity<Launcher>,
    /// Opening a window takes a moment.
    handle: Option<WindowHandle<WindowFrame>>,
}

pub struct Windows {
    backend: Backend,
    state: State,
    preferences: Preferences,
    /// The one that was used last is the last one.
    open: Vec<OpenWindow>,
    /// The prompt that is open, and the window it is in. The others wait for its answer.
    prompt: Option<(i64, EntityId)>,
    is_quitting: bool,
    /// What the menu bar shows.
    menu_bar: String,
}

impl Windows {
    pub fn new(backend: Backend) -> Self {
        Self {
            backend,
            state: State::default(),
            preferences: Preferences::default(),
            open: Vec::new(),
            prompt: None,
            is_quitting: false,
            menu_bar: String::new(),
        }
    }

    /// Makes the menu bar and the keyboard work, with or without a window.
    pub fn listen(windows: &Entity<Self>, cx: &mut App) {
        menu_bar::bind_keys(cx);
        windows.update(cx, |this, cx| this.update_menu_bar(cx));

        cx.on_action(|_: &menu_bar::Hide, cx| cx.hide());
        cx.on_action(|_: &menu_bar::HideOthers, cx| cx.hide_other_apps());
        cx.on_action(|_: &menu_bar::ShowAll, cx| cx.unhide_other_apps());
        cx.on_action(|_: &menu_bar::ArrangeInFront, _| desktop::arrange_in_front());
        on_action(windows, cx, |this, _: &menu_bar::Quit, cx| this.quit(cx));
        on_action(windows, cx, |this, _: &menu_bar::ShowLibrary, cx| {
            this.show(Kind::Library, cx);
        });
        on_action(windows, cx, |this, _: &menu_bar::CloseWindow, cx| {
            this.with_active(cx, Launcher::close_window);
        });
        on_action(windows, cx, |this, _: &menu_bar::Minimize, cx| {
            this.with_active(cx, |_, window, _| window.minimize_window());
        });
        on_action(windows, cx, |this, _: &menu_bar::Zoom, cx| {
            this.with_active(cx, |_, window, _| window.zoom_window());
        });
        on_action(windows, cx, |this, action: &Prism, cx| {
            this.trigger(&action.name, cx);
        });
        on_action(windows, cx, |this, action: &SetAppearance, cx| {
            let look = Look {
                appearance: action.appearance,
                ..Look::of(cx)
            };
            this.set_look(look, cx);
        });
        on_action(windows, cx, |this, action: &ShowPage, cx| {
            let id = this.state.selection.id.clone();
            this.show_instance(&id, &action.page, cx);
        });
        on_action(windows, cx, |this, action: &LaunchInstance, cx| {
            if !this.raise_prompt(cx) {
                this.backend.activate(&action.id);
            }
        });
        on_action(windows, cx, |this, action: &ChooseAccount, cx| {
            let account = this.state.account_items().get(action.index);
            if let Some(id) = account.map(|item| item.id.clone())
                && !this.raise_prompt(cx)
            {
                this.backend.choose_menu_item(&id);
            }
        });
    }

    /// Someone clicked the icon in the Dock, and no window was there to come to the front.
    pub fn reopen(&mut self) {
        self.is_quitting = false;
        if self.open.is_empty() {
            self.backend.present();
        }
    }

    /// Hands what Prism says to the windows that show it.
    pub fn handle(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Present => {
                self.is_quitting = false;
                self.show(Kind::Library, cx);
                cx.activate(true);
            }
            Event::State(state) => {
                self.state = *state;
                self.update_menu_bar(cx);
                for window in &self.open {
                    let state = self.state.clone();
                    window
                        .launcher
                        .update(cx, |launcher, cx| launcher.set_state(state, cx));
                }
            }
            Event::Settings(preferences) => {
                self.preferences = *preferences;
                for window in &self.open {
                    let preferences = self.preferences.clone();
                    window
                        .launcher
                        .update(cx, |launcher, cx| launcher.set_preferences(preferences, cx));
                }
            }
            Event::Dismiss => {
                // Prism opens the first one again when the game ends.
                for handle in self.open.iter().filter_map(|window| window.handle) {
                    _ = handle.update(cx, |_, window, _| window.remove_window());
                }
            }
            Event::ShowSettings { section } => {
                let launcher = self.show(Kind::Settings, cx);
                launcher.update(cx, |launcher, cx| launcher.show_settings(&section, cx));
            }
            Event::ShowInstance { id, section } => self.show_instance(&id, &section, cx),
            Event::InstanceClosed { id, new_id } => self.instance_closed(&id, &new_id, cx),
            Event::InstanceEnded { id } => {
                for window in self.about(&id) {
                    if window.launcher.read(cx).is_for_game() {
                        close(window, cx);
                    }
                }
            }
            Event::Instance(details) => {
                for window in self.about(&details.id) {
                    let details = (*details).clone();
                    window
                        .launcher
                        .update(cx, |launcher, cx| launcher.set_instance(details, cx));
                }
            }
            Event::Page {
                page,
                instance,
                content,
            } => {
                let shows = |kind: &Kind| match kind {
                    Kind::Settings => instance.is_empty(),
                    kind => kind.instance() == Some(&instance),
                };
                for window in self.open.iter().filter(|window| shows(&window.kind)) {
                    let (page, content) = (page.clone(), content.clone());
                    window
                        .launcher
                        .update(cx, |launcher, cx| launcher.set_page(page, content, cx));
                }
            }
            Event::Pack(pack) => {
                for window in self.about(&pack.instance) {
                    let pack = (*pack).clone();
                    window
                        .launcher
                        .update(cx, |launcher, cx| launcher.set_pack(pack, cx));
                }
            }
            Event::Log(update) => {
                let kind = Kind::Instance(update.instance.clone());
                if let Some(window) = self.open.iter().find(|window| window.kind == kind) {
                    window
                        .launcher
                        .update(cx, |launcher, cx| launcher.add_log(update, cx));
                }
            }
            // Its window was just closed, along with all others.
            Event::Catalog(_) if self.is_quitting => {}
            Event::Catalog(catalog) => {
                // Prism says it again whenever something changes, which must not raise the window.
                let known = self.find(&Kind::Browser);
                let launcher = known.unwrap_or_else(|| self.open(Kind::Browser, cx));
                launcher.update(cx, |launcher, cx| launcher.set_catalog(*catalog, cx));
            }
            Event::CatalogProject(project) => {
                if let Some(launcher) = self.find(&Kind::Browser) {
                    launcher.update(cx, |launcher, cx| launcher.set_project(*project, cx));
                }
            }
            Event::CatalogClosed => {
                if let Some(index) = self.position(&Kind::Browser) {
                    let window = self.open.remove(index);
                    // It is gone already, so there is nothing left to tell Prism.
                    window
                        .launcher
                        .update(cx, |launcher, _| launcher.forget_catalog());
                    close(&window, cx);
                    self.move_prompt(window.launcher.entity_id(), cx);
                    self.closed_any();
                }
            }
            Event::Prompt(prompt) => {
                let place = match self.prompt {
                    // One that opens on top of another belongs to the same window.
                    Some((_, place)) => self
                        .open
                        .iter()
                        .find(|window| window.launcher.entity_id() == place)
                        .map(|window| window.launcher.clone()),
                    None => None,
                };
                let launcher = place
                    .or_else(|| self.open.last().map(|window| window.launcher.clone()))
                    .unwrap_or_else(|| self.open(Kind::Library, cx));
                self.prompt = Some((prompt.id, launcher.entity_id()));
                launcher.update(cx, |launcher, cx| launcher.set_prompt(*prompt, cx));
                self.block_others(cx);
            }
            Event::PromptClosed { id } => {
                for window in &self.open {
                    window
                        .launcher
                        .update(cx, |launcher, cx| launcher.close_prompt(id, cx));
                }
                if self.prompt.take_if(|(open, _)| *open == id).is_some() {
                    self.block_others(cx);
                    // Prism didn't listen to this meanwhile.
                    if let Some(id) = self.open.last().and_then(|window| window.kind.instance()) {
                        self.backend.select(id);
                    }
                }
            }
            Event::WindowOpened { process } => desktop::activate_process(process),
            Event::WindowsClosed => cx.activate(true),
            Event::Exited { success } => {
                if !success {
                    eprintln!(
                        "polyhedron: Prism stopped unexpectedly. Its logs folder may say why."
                    );
                }
            }
        }
    }

    /// Changes what all windows look like, those that Prism draws included.
    pub(crate) fn set_look(&mut self, look: Look, cx: &mut Context<Self>) {
        let theme = look.prism_theme();
        if Look::of(cx).prism_theme() != theme {
            self.backend.set("", "ApplicationTheme", &json!(theme));
        }
        look.set(cx);
        self.update_menu_bar(cx);
    }

    fn update_menu_bar(&mut self, cx: &App) {
        if let Some(content) = menu_bar::update(&self.state, &self.menu_bar, cx) {
            self.menu_bar = content;
        }
    }

    fn position(&self, kind: &Kind) -> Option<usize> {
        self.open.iter().position(|window| window.kind == *kind)
    }

    fn find(&self, kind: &Kind) -> Option<Entity<Launcher>> {
        self.position(kind)
            .map(|index| self.open[index].launcher.clone())
    }

    /// The windows about an instance.
    fn about<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a OpenWindow> {
        self.open
            .iter()
            .filter(move |window| window.kind.instance() == Some(id))
    }

    /// Brings a window to the front, or opens it.
    pub(crate) fn show(&mut self, kind: Kind, cx: &mut Context<Self>) -> Entity<Launcher> {
        let Some(index) = self.position(&kind) else {
            return self.open(kind, cx);
        };
        if let Some(handle) = self.open[index].handle {
            cx.defer(move |cx| {
                _ = handle.update(cx, |_, window, _| window.activate_window());
            });
        }
        self.open[index].launcher.clone()
    }

    fn open(&mut self, kind: Kind, cx: &mut Context<Self>) -> Entity<Launcher> {
        let windows = cx.weak_entity();
        let launcher = cx.new(|cx| {
            let mut launcher = Launcher::new(self.backend.clone(), cx);
            launcher.windows = Some(windows);
            launcher.set_state(self.state.clone(), cx);
            launcher.set_preferences(self.preferences.clone(), cx);
            launcher
        });
        let front = self.open.iter().rev().find_map(|window| window.handle);
        self.open.push(OpenWindow {
            kind: kind.clone(),
            launcher: launcher.clone(),
            handle: None,
        });
        self.block_others(cx);

        let content = launcher.clone();
        cx.spawn(async move |this, cx| {
            let opening = cx.update(|cx| {
                let window = front
                    .and_then(|front| {
                        front
                            .update(cx, |_, front, cx| kind.window().in_front_of(front, cx))
                            .ok()
                    })
                    .unwrap_or_else(|| kind.window());
                window.open_handle(cx, move |window, cx| {
                    content.update(cx, |launcher, cx| launcher.window_opened(window, cx));
                    content
                })
            });
            let opened = opening.await;
            _ = this.update(cx, |this, cx| this.opened(&launcher, opened, cx));
        })
        .detach();
        self.open[self.open.len() - 1].launcher.clone()
    }

    fn opened(
        &mut self,
        launcher: &Entity<Launcher>,
        opened: anyhow::Result<WindowHandle<WindowFrame>>,
        cx: &mut Context<Self>,
    ) {
        let index = self
            .open
            .iter()
            .position(|window| window.launcher == *launcher);
        match (opened, index) {
            (Ok(handle), Some(index)) => self.open[index].handle = Some(handle),
            // What it was for ended before it was there.
            (Ok(handle), None) => {
                _ = handle.update(cx, |_, window, _| window.remove_window());
            }
            (Err(error), index) => {
                eprintln!("polyhedron: couldn't open a window: {error:#}");
                if let Some(index) = index {
                    let window = self.open.remove(index);
                    window
                        .launcher
                        .update(cx, |launcher, _| launcher.window_closed());
                    self.closed_any();
                }
            }
        }
    }

    /// A window is in front now, and what is about the selected instance is about this one.
    pub(crate) fn activated(&mut self, launcher: EntityId) {
        if let Some(index) = self
            .open
            .iter()
            .position(|window| window.launcher.entity_id() == launcher)
        {
            let window = self.open.remove(index);
            if let Some(id) = window.kind.instance() {
                self.backend.select(id);
            }
            self.open.push(window);
        }
    }

    /// Someone closed a window.
    pub fn closed(&mut self, id: WindowId, cx: &mut Context<Self>) {
        let is_it =
            |window: &OpenWindow| window.handle.is_some_and(|handle| handle.window_id() == id);
        if let Some(index) = self.open.iter().position(is_it) {
            let window = self.open.remove(index);
            window
                .launcher
                .update(cx, |launcher, _| launcher.window_closed());
            self.move_prompt(window.launcher.entity_id(), cx);
            self.closed_any();
        }
    }

    /// Without windows, macOS keeps programs open, and other systems don't.
    fn closed_any(&mut self) {
        if self.open.is_empty() && (self.is_quitting || !cfg!(target_os = "macos")) {
            self.backend.close();
        }
    }

    /// If a window closes that has a prompt, another one has to take over.
    fn move_prompt(&mut self, from: EntityId, cx: &mut Context<Self>) {
        let Some((id, _)) = self.prompt.take_if(|(_, place)| *place == from) else {
            return;
        };
        if let Some(window) = self.open.last() {
            self.prompt = Some((id, window.launcher.entity_id()));
        }
        // Prism only says something again when it changes.
        self.backend.repeat_prompt();
        self.block_others(cx);
    }

    /// Lets only the window with the prompt be used.
    fn block_others(&self, cx: &mut Context<Self>) {
        for window in &self.open {
            let is_blocked = self
                .prompt
                .is_some_and(|(_, place)| place != window.launcher.entity_id());
            window
                .launcher
                .update(cx, |launcher, cx| launcher.set_blocked(is_blocked, cx));
        }
    }

    /// Shows the prompt that has to be answered before anything else, if there is one.
    pub(crate) fn raise_prompt(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((_, place)) = self.prompt else {
            return false;
        };
        let window = self
            .open
            .iter()
            .find(|window| window.launcher.entity_id() == place);
        if let Some(handle) = window.and_then(|window| window.handle) {
            cx.defer(move |cx| {
                _ = handle.update(cx, |_, window, _| window.activate_window());
            });
        }
        true
    }

    /// Triggers an action of Prism's main window, or chooses what is only in its menus.
    fn trigger(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.raise_prompt(cx) {
            return;
        }
        let is_adding = self
            .find(&Kind::Browser)
            .is_some_and(|browser| browser.read(cx).takes_modpacks());
        match name {
            "actionAddInstance" if is_adding => _ = self.show(Kind::Browser, cx),
            _ if name.starts_with('#') => self.backend.choose_menu_item(name),
            _ => self.backend.trigger(name),
        }
    }

    pub(crate) fn show_instance(&mut self, id: &str, page: &str, cx: &mut Context<Self>) {
        if !id.is_empty() {
            let launcher = self.show(Kind::for_page(id, page), cx);
            launcher.update(cx, |launcher, cx| launcher.show_instance(id, page, cx));
        }
    }

    /// The instance was deleted, or got a new id with its new name.
    fn instance_closed(&mut self, id: &str, new_id: &str, cx: &mut Context<Self>) {
        for window in &mut self.open {
            if window.kind.instance() != Some(id) {
                continue;
            }
            if new_id.is_empty() {
                close(window, cx);
                continue;
            }
            let page = match window.kind {
                Kind::Worlds(_) => "worlds",
                Kind::Screenshots(_) => "screenshots",
                _ => "",
            };
            window.kind = Kind::for_page(new_id, page);
            window
                .launcher
                .update(cx, |launcher, cx| launcher.show_instance(new_id, page, cx));
        }
    }

    /// Closes all windows, which is how Prism is told to quit, once its games have ended.
    fn quit(&mut self, cx: &mut Context<Self>) {
        self.is_quitting = true;
        for window in &self.open {
            close(window, cx);
        }
        self.closed_any();
    }

    /// Does something with the window in front.
    fn with_active(
        &self,
        cx: &mut Context<Self>,
        action: impl FnOnce(&mut Launcher, &mut Window, &mut Context<Launcher>) + 'static,
    ) {
        let active = cx.active_window();
        let window = self
            .open
            .iter()
            .find(|window| window.handle.map(Into::into) == active && active.is_some());
        if let Some((handle, launcher)) =
            window.and_then(|window| Some((window.handle?, window.launcher.clone())))
        {
            cx.defer(move |cx| {
                _ = handle.update(cx, |_, window, cx| {
                    launcher.update(cx, |launcher, cx| action(launcher, window, cx));
                });
            });
        }
    }
}

/// Closes a window without asking, but saves what is being typed.
fn close(window: &OpenWindow, cx: &mut App) {
    if let Some(handle) = window.handle {
        let launcher = window.launcher.clone();
        cx.defer(move |cx| {
            _ = handle.update(cx, |_, window, cx| {
                launcher.update(cx, |launcher, cx| launcher.save_and_close(window, cx));
            });
        });
    }
}

/// Listens to an action wherever it comes from. The window that it comes from is busy until later.
fn on_action<A: gpui::Action>(
    windows: &Entity<Windows>,
    cx: &mut App,
    act: fn(&mut Windows, &A, &mut Context<Windows>),
) {
    let windows = windows.clone();
    cx.on_action(move |action: &A, cx| {
        let (windows, action) = (windows.clone(), action.boxed_clone());
        cx.defer(move |cx| {
            if let Some(action) = action.as_any().downcast_ref::<A>() {
                windows.update(cx, |windows, cx| act(windows, action, cx));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worlds_and_screenshots_have_windows_of_their_own() {
        assert_eq!(Kind::for_page("a", "servers"), Kind::Worlds("a".into()));
        assert_eq!(
            Kind::for_page("a", "screenshots"),
            Kind::Screenshots("a".into())
        );
        assert_eq!(Kind::for_page("a", "console"), Kind::Instance("a".into()));
        assert_eq!(Kind::Browser.instance(), None);
    }
}

//! The pages of an instance: what it is made of, what is in it, and how it is launched.

use crate::{
    backend::{InstanceDetails, LogUpdate, Pack, Row},
    catalog::INSTANCE_SETTINGS,
    form::{Scope, monospace},
    icons::{self, icon},
    library::{accent_glass, control_glass},
    page::{badge, card, heading, navigation, note, placeholder, section_icon, small_button},
    theme,
    view::{Launcher, MenuPlace, OpenMenu, Screen, instance_icon},
};
use havasu_ui::{
    Symbol, WindowButtons,
    gpui::{
        AnyElement, ClickEvent, FontWeight, Hsla, ListHorizontalSizingBehavior, ObjectFit, Role,
        ScrollHandle, ScrollStrategy, StyledImage as _, UniformListScrollHandle, img, uniform_list,
    },
    prelude::*,
};
use std::{ops::Range, path::PathBuf, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstanceSection {
    Overview,
    Version,
    Content,
    Worlds,
    Screenshots,
    Logs,
    Settings,
}

impl InstanceSection {
    /// What is in the window to edit an instance. The others have windows of their own.
    const EDITED: [Self; 5] = [
        Self::Overview,
        Self::Version,
        Self::Content,
        Self::Logs,
        Self::Settings,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Version => "Version",
            Self::Content => "Mods & Packs",
            Self::Worlds => "Worlds & Servers",
            Self::Screenshots => "Screenshots",
            Self::Logs => "Logs",
            Self::Settings => "Settings",
        }
    }

    fn symbol(self) -> Symbol {
        match self {
            Self::Overview => icons::OVERVIEW,
            Self::Version => icons::VERSION,
            Self::Content => icons::CONTENT,
            Self::Worlds => icons::WORLDS,
            Self::Screenshots => icons::SCREENSHOTS,
            Self::Logs => icons::LOGS,
            Self::Settings => icons::SLIDERS,
        }
    }
}

/// The kinds of content, by the names of Prism's pages. Most instances have only some of them.
const CONTENT: [(&str, &str); 7] = [
    ("mods", "Mods"),
    ("coremods", "Core mods"),
    ("nilmods", "Nilmods"),
    ("resourcepacks", "Resource packs"),
    ("texturepacks", "Texture packs"),
    ("shaderpacks", "Shaders"),
    ("datapacks", "Data packs"),
];

/// The two pages of the window for worlds and servers.
const PLACES: [(&str, &str, Symbol); 2] = [
    ("worlds", "Worlds", icons::WORLDS),
    ("servers", "Servers", icons::SERVERS),
];

/// What the pages of an instance show.
pub struct InstanceScreen {
    pub(crate) id: String,
    section: InstanceSection,
    pub(crate) details: InstanceDetails,
    pack: Option<Pack>,
    /// One of [`CONTENT`].
    content: &'static str,
    /// Either `worlds` or `servers`.
    place: &'static str,
    settings: usize,
    query: SharedString,
    log: Log,
    scroll: ScrollHandle,
    list: UniformListScrollHandle,
    /// Whether it is only here because its game started.
    is_for_game: bool,
}

impl InstanceScreen {
    pub(crate) fn window_title(&self) -> SharedString {
        let name = &self.details.name;
        match self.section {
            InstanceSection::Worlds | InstanceSection::Screenshots => {
                format!("{name} – {}", self.section.title()).into()
            }
            _ => name.clone().into(),
        }
    }
}

#[derive(Default)]
struct Log {
    source: String,
    sources: Vec<String>,
    is_cut: bool,
    lines: Vec<(i64, SharedString)>,
    query: SharedString,
    /// The lines that match the query, if there is one.
    matches: Option<Vec<usize>>,
    scroll: UniformListScrollHandle,
}

impl Log {
    /// More than this is slow to send again, and more than anyone reads.
    const LIMIT: usize = 100_000;

    fn update(&mut self, update: LogUpdate) {
        let was_at_end = self.scroll.is_scrolled_to_end().unwrap_or(true);
        if update.reset {
            self.lines.clear();
        }
        let first = self.lines.len();
        self.lines.extend(
            update
                .lines
                .into_iter()
                .map(|(level, text)| (level, text.replace('\t', "    ").into())),
        );
        self.sources = update.sources;
        self.is_cut |= update.is_cut;
        if self.lines.len() > Self::LIMIT {
            self.lines.drain(..self.lines.len() - Self::LIMIT);
            self.is_cut = true;
            self.search(self.query.clone());
        } else if update.reset {
            self.is_cut = update.is_cut;
            self.search(self.query.clone());
        } else if let Some(matches) = &mut self.matches {
            let query = self.query.to_lowercase();
            matches.extend(
                (first..self.lines.len())
                    .filter(|index| self.lines[*index].1.to_lowercase().contains(&query)),
            );
        }
        // Keeps following the game, unless someone scrolled up to read.
        if was_at_end {
            self.scroll.scroll_to_bottom();
        }
    }

    fn search(&mut self, query: SharedString) {
        let lowercase = query.to_lowercase();
        self.matches = (!query.is_empty()).then(|| {
            (0..self.lines.len())
                .filter(|index| self.lines[*index].1.to_lowercase().contains(&lowercase))
                .collect()
        });
        self.query = query;
    }

    fn len(&self) -> usize {
        self.matches.as_ref().map_or(self.lines.len(), Vec::len)
    }

    fn line(&self, index: usize) -> Option<&(i64, SharedString)> {
        let index = match &self.matches {
            Some(matches) => *matches.get(index)?,
            None => index,
        };
        self.lines.get(index)
    }
}

/// The color of a line, by Prism's `MessageLevel`.
fn level_color(level: i64) -> Hsla {
    match level {
        2 | 9 | 10 => theme::destructive().into(),
        8 => theme::warning().into(),
        3 => theme::accent_icon().into(),
        4 | 5 => theme::text().opacity(0.45),
        _ => theme::text().opacity(0.82),
    }
}

impl Launcher {
    /// Shows an instance. Prism calls the sections by the names of its own pages.
    pub fn show_instance(&mut self, id: &str, page: &str, cx: &mut Context<Self>) {
        if id.is_empty() {
            return;
        }
        let is_console = page == "console";
        let section = match page {
            "console" | "logs" => InstanceSection::Logs,
            "version" => InstanceSection::Version,
            "mods" => InstanceSection::Content,
            "settings" => InstanceSection::Settings,
            "worlds" | "servers" => InstanceSection::Worlds,
            "screenshots" => InstanceSection::Screenshots,
            _ => InstanceSection::Overview,
        };
        let has_page = !page.is_empty();
        let is_open = matches!(&self.screen, Screen::Instance(screen) if screen.id == id);
        if !is_open {
            self.leave_screen();
            // What can be done with an instance is about the selected one.
            self.select(id, cx);
            // The settings have what the ones of an instance are compared to.
            self.backend.watch_settings(true);
            self.backend.open_instance(id);
            // The name is what the window is called until the rest arrives.
            let instances = self.state.groups.iter().flat_map(|group| &group.instances);
            let details = instances
                .clone()
                .find(|instance| instance.id == id)
                .map(|instance| InstanceDetails {
                    name: instance.name.clone(),
                    icon: instance.icon.clone(),
                    running: instance.running,
                    ..InstanceDetails::default()
                })
                .unwrap_or_default();
            self.screen = Screen::Instance(Box::new(InstanceScreen {
                id: id.to_owned(),
                section,
                details,
                pack: None,
                content: "",
                place: "worlds",
                settings: 0,
                query: SharedString::default(),
                log: Log::default(),
                scroll: ScrollHandle::new(),
                list: UniformListScrollHandle::new(),
                is_for_game: is_console,
            }));
        }
        // A window that is only brought to the front stays where it was.
        if !is_open || has_page {
            self.show_instance_section(section, cx);
        }
        if is_console {
            self.choose_log("", cx);
        }
    }

    pub(crate) fn show_instance_section(
        &mut self,
        section: InstanceSection,
        cx: &mut Context<Self>,
    ) {
        let Screen::Instance(screen) = &mut self.screen else {
            return;
        };
        let is_new = screen.section != section;
        screen.section = section;
        if is_new {
            screen.query = SharedString::default();
            screen.scroll.set_offset(Default::default());
            screen.is_for_game &= section == InstanceSection::Logs;
        }
        let has_log = !screen.log.sources.is_empty() || !screen.log.lines.is_empty();
        match section {
            InstanceSection::Overview => {}
            InstanceSection::Version => {
                self.open_page("version");
                self.open_pack();
            }
            InstanceSection::Content => {
                let kind = self.content_kind();
                self.open_page(kind);
            }
            InstanceSection::Worlds => {
                self.open_page("worlds");
                self.open_page("servers");
            }
            InstanceSection::Screenshots => self.open_page("screenshots"),
            InstanceSection::Logs if !has_log => self.choose_log("", cx),
            InstanceSection::Logs => {}
            InstanceSection::Settings => self.open_page("worlds"),
        }
        cx.notify();
    }

    pub fn set_instance(&mut self, details: InstanceDetails, cx: &mut Context<Self>) {
        if let Screen::Instance(screen) = &mut self.screen
            && screen.id == details.id
        {
            screen.details = details;
            // Which kinds of content there are is only known now.
            if screen.section == InstanceSection::Content {
                let kind = self.content_kind();
                self.open_page(kind);
            } else if screen.section == InstanceSection::Version {
                self.open_pack();
            }
            cx.notify();
        }
    }

    /// Looks for updates of the modpack, if the instance came from one.
    fn open_pack(&mut self) {
        if let Screen::Instance(screen) = &self.screen
            && screen.pack.is_none()
            && screen
                .details
                .pages
                .iter()
                .any(|page| page == "managed_pack")
        {
            self.backend.open_page("managed_pack");
        }
    }

    pub fn set_pack(&mut self, pack: Pack, cx: &mut Context<Self>) {
        if let Screen::Instance(screen) = &mut self.screen {
            screen.pack = Some(pack);
            cx.notify();
        }
    }

    pub fn add_log(&mut self, update: LogUpdate, cx: &mut Context<Self>) {
        if let Screen::Instance(screen) = &mut self.screen
            && screen.log.source == update.source
        {
            screen.log.update(update);
            cx.notify();
        }
    }

    /// Whether the window is only here because its game started, and should close with it.
    pub(crate) fn is_for_game(&self) -> bool {
        matches!(&self.screen, Screen::Instance(screen) if screen.is_for_game)
    }

    fn choose_log(&mut self, source: &str, cx: &mut Context<Self>) {
        if let Screen::Instance(screen) = &mut self.screen {
            screen.log = Log {
                source: source.to_owned(),
                sources: std::mem::take(&mut screen.log.sources),
                ..Log::default()
            };
            self.backend.choose_log(source);
            cx.notify();
        }
    }

    /// The kinds of content that this instance can have.
    fn content_kinds(&self) -> Vec<(&'static str, &'static str)> {
        let Screen::Instance(screen) = &self.screen else {
            return Vec::new();
        };
        CONTENT
            .into_iter()
            .filter(|(name, _)| screen.details.pages.iter().any(|page| page == name))
            .collect()
    }

    fn content_kind(&self) -> &'static str {
        let kinds = self.content_kinds();
        let chosen = match &self.screen {
            Screen::Instance(screen) => screen.content,
            _ => "",
        };
        kinds
            .iter()
            .find(|(name, _)| *name == chosen)
            .or(kinds.first())
            .map_or("mods", |(name, _)| name)
    }

    pub(crate) fn instance_screen(
        &self,
        screen: &InstanceScreen,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (toolbar, content, list) = match screen.section {
            InstanceSection::Overview => self.overview(screen, cx),
            InstanceSection::Version => self.version(screen, cx),
            InstanceSection::Content => self.content(screen, cx),
            InstanceSection::Worlds => self.worlds(screen, cx),
            InstanceSection::Screenshots => return self.screenshots_window(screen, window, cx),
            InstanceSection::Logs => self.logs(screen, cx),
            InstanceSection::Settings => self.instance_settings(screen, cx),
        };
        let bar = list.and_then(|list| self.selection_bar(list, cx));
        self.page_frame(
            self.instance_navigation(screen, cx),
            toolbar,
            content,
            bar,
            window,
        )
        .into_any_element()
    }

    fn instance_navigation(
        &self,
        screen: &InstanceScreen,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let details = &screen.details;
        let is_running = details.running;
        let is_worlds = screen.section == InstanceSection::Worlds;
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_h_0()
            .px(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(8.))
                    .pb(px(16.))
                    .child(instance_icon(&details.icon, px(40.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::BOLD)
                                    .line_clamp(2)
                                    .child(details.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .line_height(px(16.))
                                    .text_color(theme::sidebar_secondary_text())
                                    .child(if is_running {
                                        "Running".to_owned()
                                    } else {
                                        details.version.clone()
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .when(!is_worlds, |list| {
                        let sections = InstanceSection::EDITED;
                        list.child(
                            sections
                                .into_iter()
                                .fold(
                                    navigation(
                                        "sections",
                                        sections.iter().position(|it| *it == screen.section),
                                    ),
                                    |list, section| {
                                        list.item(section.title(), section_icon(section.symbol()))
                                    },
                                )
                                .on_change(cx.listener(move |this, index: &usize, _, cx| {
                                    this.show_instance_section(sections[*index], cx);
                                })),
                        )
                    })
                    .when(is_worlds, |list| {
                        let selected = PLACES.iter().position(|(place, ..)| *place == screen.place);
                        list.child(
                            PLACES
                                .into_iter()
                                .fold(
                                    navigation("places", selected),
                                    |list, (_, title, symbol)| {
                                        list.item(title, section_icon(symbol))
                                    },
                                )
                                .on_change(cx.listener(|this, index: &usize, window, cx| {
                                    this.focus(window, cx);
                                    if let Screen::Instance(screen) = &mut this.screen {
                                        screen.place = PLACES[*index].0;
                                        screen.scroll.set_offset(Default::default());
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(div().flex_1())
            .child(div().pb(px(18.)).px(px(4.)).child(if is_running {
                Button::new("stop", "Stop")
                    .symbol(icons::STOP)
                    .symbol_font(px(17.), FontWeight::NORMAL)
                    .button_style(ButtonStyle::Custom(control_glass()))
                    .label_color(theme::destructive())
                    .font(px(14.), FontWeight::SEMIBOLD)
                    .frame(px(172.), px(38.))
                    .on_click(cx.listener(|this, _, _, _| {
                        this.backend.trigger("actionKillInstance");
                    }))
            } else {
                Button::new("launch", "Launch")
                    .symbol(icons::PLAY)
                    .symbol_font(px(12.), FontWeight::NORMAL)
                    .button_style(ButtonStyle::Custom(accent_glass()))
                    .label_color(theme::on_accent())
                    .font(px(14.), FontWeight::BOLD)
                    .frame(px(172.), px(38.))
                    .on_click(cx.listener(|this, _, _, _| {
                        this.backend.trigger("actionLaunchInstance");
                    }))
            }))
    }

    /// The scrolling part of a page with cards.
    fn cards(screen: &InstanceScreen, cards: Vec<AnyElement>) -> AnyElement {
        div()
            .id("cards")
            .track_scroll(&screen.scroll)
            .size_full()
            .overflow_y_scroll()
            .pt(px(68.))
            // Enough to scroll the last row out from behind the bar for selected rows.
            .pb(px(76.))
            .px(px(24.))
            .children(cards)
            .into_any_element()
    }

    fn overview(
        &self,
        screen: &InstanceScreen,
        cx: &Context<Self>,
    ) -> (Toolbar, AnyElement, Option<&'static str>) {
        let details = &screen.details;
        let mut played = Vec::new();
        if !details.last_played.is_empty() {
            played.push(format!("Last played {}", details.last_played));
        }
        if !details.total_duration.is_empty() {
            played.push(format!("{} in total", details.total_duration));
        }
        let versions = std::iter::once(format!("Minecraft {}", details.version))
            .filter(|_| !details.version.is_empty())
            .chain(details.loaders.iter().cloned());
        let header = div()
            .flex()
            .items_center()
            .gap(px(20.))
            .pb(px(22.))
            .child(
                div()
                    .id("change-icon")
                    .role(Role::Button)
                    .aria_label("Change icon")
                    .relative()
                    .group("icon")
                    .rounded(px(18.))
                    .on_click(cx.listener(|this, _, _, _| {
                        this.backend.trigger("actionChangeInstIcon");
                    }))
                    .child(instance_icon(&details.icon, px(84.)))
                    .child(
                        // Dims the icon under the pointer, to say that it can be changed.
                        div()
                            .absolute()
                            .inset(px(-6.))
                            .rounded(px(20.))
                            .group_hover("icon", |cover| cover.bg(theme::text().opacity(0.1))),
                    )
                    .child(
                        div().absolute().right(px(-7.)).bottom(px(-7.)).child(
                            // Its glass keeps clicks from reaching the icon behind it.
                            self.round_button("edit-icon", "Change icon", icons::EDIT, 18.)
                                .frame(px(28.), px(28.))
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.backend.trigger("actionChangeInstIcon");
                                })),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .gap(px(9.))
                    .min_w_0()
                    .child(
                        TextField::new(
                            SharedString::from(format!("{}/name", screen.id)),
                            "Name",
                            details.name.clone(),
                        )
                        .placeholder("Name")
                        .control_size(ControlSize::ExtraLarge)
                        .on_commit(cx.listener(
                            |this, name: &SharedString, _, cx| {
                                this.rename_instance(name.trim(), cx);
                            },
                        )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .children(versions.map(|text| badge(text, theme::accent_icon().into())))
                            .when(details.crashed, |badges| {
                                badges
                                    .child(badge("Crashed last time", theme::destructive().into()))
                            }),
                    )
                    .when(!played.is_empty(), |column| {
                        column.child(
                            div()
                                .truncate()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(theme::secondary_text())
                                .child(played.join(" · ")),
                        )
                    }),
            );

        let action = |title: &'static str, symbol: Symbol, action: &'static str| {
            let is_enabled = self.can(action);
            let is_delete = action == "actionDeleteInstance";
            div()
                .id(action)
                .role(Role::Button)
                .aria_label(title)
                .relative()
                .flex()
                .flex_1()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .py(px(8.))
                // The card around it has corners of 14, and is 4 larger.
                .rounded(px(10.))
                .text_size(px(11.5))
                .text_color(theme::text().opacity(0.8))
                .when(is_enabled, |button| {
                    button
                        .hover(|button| button.bg(theme::text().opacity(0.05)))
                        .active(|button| button.opacity(0.6))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if action == "actionExportInstance" {
                                let place = MenuPlace::Below("export-overview");
                                this.open_menu("export", place, cx);
                            } else {
                                this.backend.trigger(action);
                            }
                        }))
                })
                .when(!is_enabled, |button| button.opacity(0.35))
                .when(action == "actionExportInstance", |button| {
                    button.child(self.anchor("export-overview"))
                })
                .child(icon(symbol, 24.).color(if is_delete {
                    theme::destructive()
                } else {
                    theme::accent_icon()
                }))
                .child(title)
        };
        let actions = div().pb(px(22.)).child(card([div()
            .flex()
            .p(px(4.))
            .child(action(
                "Folder",
                icons::INSTANCE_FOLDER,
                "actionViewSelectedInstFolder",
            ))
            .child(action("Export", icons::EXPORT, "actionExportInstance"))
            .child(action("Duplicate", icons::DUPLICATE, "actionCopyInstance"))
            .child(action(
                "Shortcut",
                icons::SHORTCUT,
                "actionCreateInstanceShortcut",
            ))
            .child(action("Delete", icons::TRASH, "actionDeleteInstance"))
            .into_any_element()]));

        let notes = div().child(heading("Notes")).child(
            div().h(px(170.)).child(
                TextField::new(
                    SharedString::from(format!("{}/notes", screen.id)),
                    "Notes",
                    details.notes.clone(),
                )
                .placeholder("Anything worth remembering about this instance")
                .multiline()
                .on_commit(cx.listener(|this, text: &SharedString, _, _| {
                    this.backend.set_notes(text);
                    if let Screen::Instance(screen) = &mut this.screen {
                        screen.details.notes = text.to_string();
                    }
                })),
            ),
        );
        let cards = [header, actions, notes].map(IntoElement::into_any_element);
        (
            Self::page_toolbar("Overview"),
            Self::cards(screen, cards.into()),
            None,
        )
    }

    fn rename_instance(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Screen::Instance(screen) = &mut self.screen
            && !name.is_empty()
            && screen.details.name != name
        {
            screen.details.name = name.to_owned();
            self.backend.rename_instance(name);
        }
        cx.notify();
    }

    /// A round button with a menu of less common actions.
    fn overflow(
        &self,
        page: &'static str,
        actions: &'static [&'static str],
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        div().relative().child(self.anchor("overflow")).child(
            self.round_button("overflow", "More", icons::MORE, 24.)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = Some(OpenMenu::Page(MenuPlace::Below("overflow"), page, actions));
                    cx.notify();
                })),
        )
    }

    /// A round button that does something with a list.
    fn page_button(
        &self,
        title: &'static str,
        symbol: Symbol,
        page: &'static str,
        action: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        self.round_button(action, title, symbol, 24.)
            .disabled(!self.can_act(page, action))
            .on_click(cx.listener(move |this, _, _, _| this.backend.act(page, action)))
    }

    /// The most important button of a page.
    fn page_main_button(
        &self,
        title: &'static str,
        page: &'static str,
        action: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(action, title)
            .button_style(ButtonStyle::Custom(accent_glass()))
            .control_size(ControlSize::ExtraLarge)
            .font(px(13.), FontWeight::SEMIBOLD)
            .label_color(theme::on_accent())
            .disabled(!self.can_act(page, action))
            .on_click(cx.listener(move |this, _, _, _| this.backend.act(page, action)))
    }

    fn version(
        &self,
        screen: &InstanceScreen,
        cx: &Context<Self>,
    ) -> (Toolbar, AnyElement, Option<&'static str>) {
        let list = self.page("version");
        let visible = Rc::new(list.rows.iter().map(|row| row.key.clone()).collect());
        let rows = list.rows.iter().map(|row| {
            let symbol = if row.key == "net.minecraft" {
                icons::OVERVIEW
            } else {
                icons::VERSION
            };
            let trailing = div()
                .flex()
                .items_center()
                .gap(px(10.))
                .when(row.custom, |trailing| {
                    trailing.child(badge("Customized", theme::warning().into()))
                })
                .children(self.row_toggle("version", row, cx));
            self.list_row("version", row, symbol, &visible, trailing, cx)
                .into_any_element()
        });
        let mut cards = Vec::new();
        if let Some(pack) = &screen.pack {
            cards.push(self.pack(screen, pack, cx));
        }
        cards.push(
            div()
                .child(heading("Components"))
                .child(card([div().p(px(4.)).children(rows).into_any_element()]))
                .child(note(
                    "What the game is put together from, in the order it is loaded.",
                ))
                .into_any_element(),
        );
        let toolbar = Self::page_toolbar("Version")
            .child(self.overflow(
                "version",
                &[
                    "actionImport_Components",
                    "actionAdd_Empty",
                    "actionAdd_Agents",
                    "actionAdd_to_Minecraft_jar",
                    "actionReplace_Minecraft_jar",
                    "",
                    "actionDownload_All",
                    "actionReload",
                    "",
                    "actionMinecraftFolder",
                    "actionLibrariesFolder",
                ],
                cx,
            ))
            .child(self.page_main_button("Install loader…", "version", "actionInstall_Loader", cx));
        (toolbar, Self::cards(screen, cards), Some("version"))
    }

    /// The modpack that the instance came from, and its updates.
    fn pack(&self, screen: &InstanceScreen, pack: &Pack, cx: &Context<Self>) -> AnyElement {
        let act = |button: &'static str| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, _| {
                this.backend.act("managed_pack", button);
            })
        };
        let selected = usize::try_from(pack.selected).ok();
        let controls = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(14.))
            .py(px(11.))
            .when(!pack.is_local && !pack.versions.is_empty(), |row| {
                row.child(
                    PopUpPicker::new(
                        "pack-version",
                        "Version of the modpack",
                        pack.versions.clone(),
                        selected,
                    )
                    .control_size(ControlSize::Large)
                    .on_change(cx.listener(|this, index: &usize, _, cx| {
                        if let Screen::Instance(screen) = &mut this.screen
                            && let Some(pack) = &mut screen.pack
                        {
                            pack.selected = i64::try_from(*index).unwrap_or(-1);
                        }
                        this.backend.choose_pack_version(*index);
                        cx.notify();
                    })),
                )
                .child(
                    small_button("updateButton", pack.update_title.clone())
                        .button_style(ButtonStyle::Custom(accent_glass()))
                        .label_color(theme::on_accent())
                        .disabled(!pack.can_update)
                        .on_click(act("updateButton")),
                )
            })
            .when(pack.can_reload, |row| {
                row.child(small_button("reloadButton", "Try again").on_click(act("reloadButton")))
            })
            .child(
                small_button("updateFromFileButton", "Update from a file…")
                    .on_click(act("updateFromFileButton")),
            );
        let mut rows = vec![
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(14.))
                .py(px(10.))
                .child(crate::page::row_icon("", icons::CONTENT, px(36.), false))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(pack.name.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(theme::secondary_text())
                                .child(format!("{} · {}", pack.version, pack.platform)),
                        ),
                )
                .into_any_element(),
            controls.into_any_element(),
        ];
        if !pack.changelog.is_empty() {
            rows.push(
                div()
                    .id("changelog")
                    .max_h(px(170.))
                    .overflow_y_scroll()
                    .px(px(14.))
                    .py(px(11.))
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(theme::text().opacity(0.75))
                    .child(pack.changelog.clone())
                    .into_any_element(),
            );
        }
        if pack.is_local {
            rows.push(
                crate::page::labeled(
                    "Address",
                    "Where the modpack is downloaded from when it is updated.",
                    div().w(px(216.)).child(
                        TextField::new(
                            SharedString::from(format!("{}/pack-address", screen.id)),
                            "Address of the modpack",
                            pack.address.clone(),
                        )
                        .placeholder("None")
                        .on_commit(cx.listener(
                            |this, address: &SharedString, _, _| {
                                this.backend.set_pack_address(address.trim());
                            },
                        )),
                    ),
                )
                .into_any_element(),
            );
        }
        div()
            .pb(px(22.))
            .child(heading("Modpack"))
            .child(card(rows))
            .into_any_element()
    }

    fn content(
        &self,
        screen: &InstanceScreen,
        cx: &Context<Self>,
    ) -> (Toolbar, AnyElement, Option<&'static str>) {
        let kinds = self.content_kinds();
        let page = self.content_kind();
        let list = self.page(page);
        let query = screen.query.to_lowercase();
        let rows: Rc<Vec<Row>> = Rc::new(
            list.rows
                .iter()
                .filter(|row| {
                    query.is_empty()
                        || [&row.name, &row.description, &row.authors, &row.file]
                            .iter()
                            .any(|text| text.to_lowercase().contains(&query))
                })
                .cloned()
                .collect(),
        );
        let visible: Rc<Vec<String>> = Rc::new(rows.iter().map(|row| row.key.clone()).collect());
        let title = kinds
            .iter()
            .find(|(name, _)| *name == page)
            .map_or("content", |(_, title)| title);
        let body = if rows.is_empty() {
            let is_filtered = !list.rows.is_empty();
            placeholder(
                icons::CONTENT,
                &if is_filtered {
                    "Nothing found".to_owned()
                } else {
                    format!("No {} yet", title.to_lowercase())
                },
                if is_filtered {
                    "Try another word."
                } else {
                    "Download some, or add files that you already have."
                },
            )
            .into_any_element()
        } else {
            uniform_list(
                (
                    "content-list",
                    kinds
                        .iter()
                        .position(|(name, _)| *name == page)
                        .unwrap_or(0),
                ),
                // The empty one leaves room for the bar. Padding would cut the list off there.
                rows.len() + 1,
                cx.processor(move |this, range: Range<usize>, _, cx| {
                    range
                        .map(|index| {
                            let Some(row) = rows.get(index) else {
                                return div().h(px(70.));
                            };
                            let trailing = div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .when(!row.provider.is_empty(), |trailing| {
                                    trailing.child(badge(
                                        row.provider.clone(),
                                        theme::text().opacity(0.6),
                                    ))
                                })
                                .children(this.row_toggle(page, row, cx));
                            div().px(px(14.)).child(this.list_row(
                                page,
                                row,
                                icons::CONTENT,
                                &visible,
                                trailing,
                                cx,
                            ))
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&screen.list)
            .size_full()
            .into_any_element()
        };
        let segments = kinds.clone();
        let content = div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(62.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.))
                    .px(px(24.))
                    .pb(px(10.))
                    .when(kinds.len() > 1, |row| {
                        row.child(
                            div().flex_none().child(
                                SegmentedPicker::new(
                                    "content-kind",
                                    kinds.iter().map(|(_, title)| *title),
                                    kinds
                                        .iter()
                                        .position(|(name, _)| *name == page)
                                        .unwrap_or(0),
                                )
                                .control_size(ControlSize::Large)
                                .on_change(cx.listener(
                                    move |this, index: &usize, _, cx| {
                                        let (name, _) = segments[*index];
                                        if let Screen::Instance(screen) = &mut this.screen {
                                            screen.content = name;
                                            screen.list = UniformListScrollHandle::new();
                                        }
                                        this.open_page(name);
                                        cx.notify();
                                    },
                                )),
                            ),
                        )
                    })
                    .child(div().flex_1().min_w(px(150.)).child(self.search_field(
                        "content-search",
                        "Search",
                        &screen.query,
                        |this, query, _| {
                            if let Screen::Instance(screen) = &mut this.screen {
                                screen.query = query;
                                screen.list.scroll_to_item(0, ScrollStrategy::Top);
                            }
                        },
                        cx,
                    ))),
            )
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element();
        let more: &'static [&'static str] = if page == "mods" {
            &[
                "actionUpdateItem",
                "actionVerifyItemDependencies",
                "actionExportMetadata",
                "",
                "actionViewConfigs",
                "actionViewFolder",
            ]
        } else {
            &["actionUpdateItem", "", "actionViewFolder"]
        };
        let toolbar = Self::page_toolbar("Mods & Packs")
            .child(self.overflow(page, more, cx))
            .child(self.page_button("Add files", icons::PLUS, page, "actionAddItem", cx))
            .when(list.actions.contains_key("actionDownloadItem"), |toolbar| {
                toolbar.child(self.page_main_button("Download…", page, "actionDownloadItem", cx))
            });
        (toolbar, content, Some(page))
    }

    fn worlds(
        &self,
        screen: &InstanceScreen,
        cx: &Context<Self>,
    ) -> (Toolbar, AnyElement, Option<&'static str>) {
        let page = screen.place;
        let is_worlds = page == "worlds";
        let list = self.page(page);
        let mut rows: Vec<&Row> = list.rows.iter().collect();
        if is_worlds {
            rows.sort_by_key(|row| row.name.to_lowercase());
        }
        let visible = Rc::new(rows.iter().map(|row| row.key.clone()).collect());
        let symbol = if is_worlds {
            icons::WORLDS
        } else {
            icons::SERVERS
        };
        let mut cards = Vec::new();
        if rows.is_empty() {
            let (title, detail) = if is_worlds {
                (
                    "No worlds yet",
                    "Create one in the game, or add one from a file.",
                )
            } else {
                ("No servers yet", "Add one here, or in the game.")
            };
            cards.push(
                div()
                    .h(px(360.))
                    .child(placeholder(symbol, title, detail))
                    .into_any_element(),
            );
        } else {
            let rows = rows.into_iter().map(|row| {
                let trailing = if is_worlds {
                    div()
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .text_right()
                        .text_color(theme::secondary_text())
                        .child(row.date.clone())
                        .child(div().child(row.size.clone()))
                } else {
                    div()
                        .text_size(px(11.5))
                        .text_color(theme::secondary_text())
                        .child(match row.players.as_str() {
                            "..." => "Looking…".to_owned(),
                            "-1" => "Offline".to_owned(),
                            players => format!("{players} online"),
                        })
                };
                self.list_row(page, row, symbol, &visible, trailing, cx)
                    .into_any_element()
            });
            cards
                .push(card([div().p(px(4.)).children(rows).into_any_element()]).into_any_element());
        }
        if !is_worlds {
            cards.extend(self.server_fields(screen, cx));
        }
        let toolbar = Self::page_toolbar(if is_worlds { "Worlds" } else { "Servers" })
            .child(self.page_button("Refresh", icons::RELOAD, page, "actionRefresh", cx))
            .when(is_worlds, |toolbar| {
                toolbar.child(self.page_button(
                    "Folder",
                    icons::FOLDER,
                    page,
                    "actionView_Folder",
                    cx,
                ))
            })
            .child(self.page_main_button(
                if is_worlds {
                    "Add world…"
                } else {
                    "Add server"
                },
                page,
                "actionAdd",
                cx,
            ));
        (toolbar, Self::cards(screen, cards), Some(page))
    }

    /// The name and address of the selected server.
    fn server_fields(&self, screen: &InstanceScreen, cx: &Context<Self>) -> Option<AnyElement> {
        let list = self.page("servers");
        let [key] = list.selection.as_slice() else {
            return None;
        };
        let row = list.rows.iter().find(|row| row.key == *key)?;
        let field = |title: &'static str, name: &'static str, value: &str| {
            let key = key.clone();
            crate::page::labeled(
                title,
                "",
                div().w(px(260.)).child(
                    TextField::new(
                        SharedString::from(format!("{}/server/{key}/{name}", screen.id)),
                        title,
                        value.to_owned(),
                    )
                    .on_commit(cx.listener(
                        move |this, value: &SharedString, _, cx| {
                            this.backend.edit_server(&key, name, value.trim());
                            let row = this
                                .pages
                                .get_mut("servers")
                                .and_then(|list| list.rows.iter_mut().find(|row| row.key == key));
                            if let Some(row) = row {
                                match name {
                                    "name" => row.name = value.trim().to_owned(),
                                    _ => row.address = value.trim().to_owned(),
                                }
                            }
                            cx.notify();
                        },
                    )),
                ),
            )
            .into_any_element()
        };
        Some(
            div()
                .pt(px(22.))
                .child(heading("Selected server"))
                .child(card([
                    field("Name", "name", &row.name),
                    field("Address", "address", &row.address),
                ]))
                .into_any_element(),
        )
    }

    /// The window with the screenshots of an instance, which has no list of sections.
    fn screenshots_window(
        &self,
        screen: &InstanceScreen,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        const PAGE: &str = "screenshots";
        const WIDTH: f32 = 200.;
        const GAP: f32 = 14.;
        const MARGIN: f32 = 24.;
        let room = f32::from(window.viewport_size().width) - MARGIN * 2.;
        let columns = (((room + GAP) / (WIDTH + GAP)) as usize).max(2);
        // As high as the picture of a game that fills the screen.
        let width = (room + GAP) / columns as f32 - GAP;
        let height = px((width * 9. / 16.).round());

        // The newest ones are first.
        let rows: Rc<Vec<Row>> = Rc::new(self.page(PAGE).rows.clone());
        let visible: Rc<Vec<String>> = Rc::new(rows.iter().map(|row| row.key.clone()).collect());
        let content = if rows.is_empty() {
            placeholder(
                icons::SCREENSHOTS,
                "No screenshots yet",
                "Press F2 in the game to take one.",
            )
            .into_any_element()
        } else {
            let lines = rows.len().div_ceil(columns);
            uniform_list(
                "screenshots",
                // The empty one leaves room for the bar. Padding would cut the list off there.
                lines + 1,
                cx.processor(move |this, range: Range<usize>, _, cx| {
                    range
                        .map(|line| {
                            let start = (line * columns).min(rows.len());
                            let end = (start + columns).min(rows.len());
                            div()
                                .flex()
                                .w_full()
                                .h(height + px(30. + GAP))
                                .gap(px(GAP))
                                .px(px(MARGIN))
                                .children(rows[start..end].iter().map(|row| {
                                    this.screenshot(row, px(width), height, &visible, cx)
                                }))
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&screen.list)
            .size_full()
            .pt(px(68.))
            .into_any_element()
        };
        let toolbar = Toolbar::new("page-toolbar")
            .when(WindowButtons::ARE_LEADING, |toolbar| {
                toolbar.child(div().w(px(70.)))
            })
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_baseline()
                    .gap(px(9.))
                    .text_size(px(17.))
                    .font_weight(FontWeight::BOLD)
                    .whitespace_nowrap()
                    .child("Screenshots")
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(theme::secondary_text())
                            .child(screen.details.name.clone()),
                    ),
            )
            .spacer()
            .child(self.page_button("Folder", icons::FOLDER, PAGE, "actionView_Folder", cx));
        Self::page_surface(toolbar, content, self.selection_bar(PAGE, cx))
            .size_full()
            .into_any_element()
    }

    fn screenshot(
        &self,
        row: &Row,
        width: havasu_ui::gpui::Pixels,
        height: havasu_ui::gpui::Pixels,
        visible: &Rc<Vec<String>>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        const PAGE: &str = "screenshots";
        let selection = &self.page(PAGE).selection;
        let is_selected = selection.contains(&row.key);
        // The name can be changed once it is the only selected one.
        let is_editing = is_selected && selection.len() == 1;
        let (key, clicked) = (row.key.clone(), visible.clone());
        div()
            .flex()
            .flex_none()
            .flex_col()
            .w(width)
            .gap(px(6.))
            .child(
                div()
                    .id(SharedString::from(row.key.clone()))
                    .role(Role::Image)
                    .aria_label(row.name.clone())
                    .aria_selected(is_selected)
                    .h(height)
                    .w_full()
                    .p(px(2.))
                    .rounded(px(13.))
                    .border_2()
                    .border_color(if is_selected {
                        theme::accent()
                    } else {
                        rgba(0x00000000)
                    })
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.focus(window, cx);
                        this.select_row(PAGE, &key, event.modifiers(), &clicked, cx);
                        if event.click_count() == 2 {
                            this.backend.act_on(PAGE, "open", &key);
                        }
                    }))
                    .on_mouse_down(havasu_ui::gpui::MouseButton::Right, {
                        let (key, visible) = (row.key.clone(), visible.clone());
                        cx.listener(
                            move |this, event: &havasu_ui::gpui::MouseDownEvent, _, cx| {
                                if !this.page(PAGE).selection.contains(&key) {
                                    this.select_row(PAGE, &key, Default::default(), &visible, cx);
                                }
                                this.menu =
                                    Some(OpenMenu::Rows(MenuPlace::Pointer(event.position), PAGE));
                                cx.notify();
                            },
                        )
                    })
                    .child(
                        div()
                            .size_full()
                            .rounded(px(9.))
                            .overflow_hidden()
                            .bg(theme::text().opacity(0.06))
                            .when(!row.icon.is_empty(), |frame| {
                                frame.child(
                                    img(PathBuf::from(&row.icon))
                                        .size_full()
                                        .rounded(px(9.))
                                        .object_fit(ObjectFit::Cover),
                                )
                            }),
                    ),
            )
            .child(div().h(px(24.)).child(if is_editing {
                let key = row.key.clone();
                TextField::new(
                    SharedString::from(format!("{}/file-name", row.key)),
                    "Name",
                    row.name.clone(),
                )
                .control_size(ControlSize::Regular)
                .on_commit(cx.listener(move |this, name: &SharedString, _, _| {
                    this.backend.rename_row(PAGE, &key, name);
                }))
                .into_any_element()
            } else {
                div()
                    .px(px(6.))
                    .truncate()
                    .text_size(px(11.5))
                    .line_height(px(20.))
                    .text_center()
                    .text_color(theme::secondary_text())
                    .child(row.name.clone())
                    .into_any_element()
            }))
    }

    fn logs(
        &self,
        screen: &InstanceScreen,
        cx: &Context<Self>,
    ) -> (Toolbar, AnyElement, Option<&'static str>) {
        let log = &screen.log;
        let is_live = log.source.is_empty();
        let font = self
            .preferences
            .values
            .get("ConsoleFont")
            .and_then(|font| font.as_str())
            .filter(|font| !font.is_empty())
            .unwrap_or(monospace())
            .to_owned();
        let size = self
            .preferences
            .values
            .get("ConsoleFontSize")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(11)
            .clamp(5, 32) as f32;
        let press = |button: &'static str| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, _| {
                this.backend.press_log_button(button);
            })
        };
        let sources: Vec<_> = std::iter::once("Current game".to_owned())
            .chain(log.sources.iter().cloned())
            .collect();
        let selected = if is_live {
            Some(0)
        } else {
            log.sources
                .iter()
                .position(|source| *source == log.source)
                .map(|index| index + 1)
        };
        let choices = sources.clone();
        let count = log.len();
        let body = if count == 0 {
            if !log.query.is_empty() {
                placeholder(icons::SEARCH, "Nothing found", "No line has this text.")
            } else if is_live {
                placeholder(
                    icons::LOGS,
                    "The game isn’t running",
                    "What it says appears here. Logs of earlier games are in the list above.",
                )
            } else {
                placeholder(icons::LOGS, "This log is empty", "")
            }
            .into_any_element()
        } else {
            uniform_list(
                "log",
                count,
                cx.processor(move |this, range: Range<usize>, _, _| {
                    let Screen::Instance(screen) = &this.screen else {
                        return Vec::new();
                    };
                    range
                        .filter_map(|index| screen.log.line(index))
                        .map(|(level, text)| {
                            div()
                                .px(px(12.))
                                .h(px((size * 1.5).round()))
                                .whitespace_nowrap()
                                .text_color(level_color(*level))
                                .child(text.clone())
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
            .track_scroll(&log.scroll)
            .size_full()
            .font_family(font)
            .text_size(px(size))
            .line_height(px((size * 1.5).round()))
            .into_any_element()
        };
        let content = div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(62.))
            .pb(px(16.))
            .px(px(16.))
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .px(px(8.))
                    .child(
                        div().flex_none().child(
                            PopUpPicker::new("log-source", "Log", sources, selected)
                                .placeholder(log.source.clone())
                                .control_size(ControlSize::Large)
                                .on_change(cx.listener(move |this, index: &usize, _, cx| {
                                    let source = match index {
                                        0 => "",
                                        _ => &choices[*index],
                                    };
                                    this.choose_log(source, cx);
                                })),
                        ),
                    )
                    .child(div().flex_1().min_w_0().child(self.search_field(
                        "log-search",
                        "Filter",
                        &log.query,
                        |this, query, _| {
                            if let Screen::Instance(screen) = &mut this.screen {
                                screen.log.search(query);
                            }
                        },
                        cx,
                    ))),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .py(px(8.))
                    .rounded(px(14.))
                    .overflow_hidden()
                    .bg(theme::log_background())
                    .child(body),
            )
            .when(log.is_cut, |content| {
                content.child(note("This log is long. Only its end is shown here."))
            })
            .into_any_element();
        let has_lines = !log.lines.is_empty();
        let button = |name: &'static str, title: &'static str, symbol: Symbol| {
            self.round_button(name, title, symbol, 24.)
                .disabled(!has_lines)
                .on_click(press(name))
        };
        let toolbar = Self::page_toolbar("Logs")
            .child(button("btnCopy", "Copy all", icons::DUPLICATE))
            .child(button("btnPaste", "Upload", icons::EXPORT))
            .child(if is_live {
                button("btnClear", "Clear", icons::TRASH)
            } else {
                button("btnDelete", "Delete this log", icons::TRASH)
            });
        (toolbar, content, None)
    }

    fn instance_settings(
        &self,
        screen: &InstanceScreen,
        cx: &Context<Self>,
    ) -> (Toolbar, AnyElement, Option<&'static str>) {
        let (_, groups) = INSTANCE_SETTINGS[screen.settings];
        let mut cards = vec![
            div()
                .flex()
                .pb(px(18.))
                .child(
                    SegmentedPicker::new(
                        "settings-part",
                        INSTANCE_SETTINGS.iter().map(|(title, _)| *title),
                        screen.settings,
                    )
                    .control_size(ControlSize::Large)
                    .on_change(cx.listener(|this, index: &usize, _, cx| {
                        if let Screen::Instance(screen) = &mut this.screen {
                            screen.settings = *index;
                            screen.scroll.set_offset(Default::default());
                        }
                        cx.notify();
                    })),
                )
                .into_any_element(),
        ];
        cards.extend(
            groups
                .iter()
                .filter_map(|group| self.settings_group(Scope::Instance, group, cx)),
        );
        (
            Self::page_toolbar("Settings"),
            Self::cards(screen, cards),
            None,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(reset: bool, lines: &[&str]) -> LogUpdate {
        LogUpdate {
            reset,
            lines: lines.iter().map(|line| (6, (*line).to_owned())).collect(),
            ..LogUpdate::default()
        }
    }

    #[test]
    fn filters_new_lines_of_a_log_too() {
        let mut log = Log::default();
        log.update(update(true, &["One cat", "two dogs"]));
        log.search("CAT".into());
        log.update(update(false, &["three cats", "four"]));
        assert_eq!(log.len(), 2);
        assert_eq!(log.line(1).map(|line| line.1.as_ref()), Some("three cats"));
        log.update(update(true, &["nothing"]));
        assert_eq!(log.len(), 0);
        log.search("".into());
        assert_eq!(log.len(), 1);
    }
}

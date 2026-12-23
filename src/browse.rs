//! The window to download mods and other content, and to add an instance. Prism has a dialog for
//! each, which does the work out of sight.

use crate::{
    backend::{Catalog, Creation, FilterGroup, GameChoice, Icon, Project, ProjectRow, Switch},
    chooser::version_row,
    icons::{self, icon},
    library::{accent_glass, control_glass},
    page::{
        badge, card, checkbox, heading, navigation, note, placeholder, row_icon, section_icon,
        small_button,
    },
    rich_text::{LinkHandler, facts, rich_text},
    theme,
    view::{Launcher, instance_icon, picture},
};
use havasu_ui::{
    Symbol,
    gpui::{
        AnyElement, ClickEvent, FontWeight, Hsla, Role, ScrollHandle, ScrollStrategy,
        UniformListScrollHandle, uniform_list,
    },
    prelude::*,
};
use serde_json::json;
use std::{collections::HashSet, ops::Range, rc::Rc, time::Duration};

/// What the first option of the menu for groups is called.
const NO_GROUP: &str = "No group";

#[derive(Default)]
pub(crate) struct Browser {
    catalog: Catalog,
    /// The icon and name of the instance that this is for.
    instance: (Icon, String),
    project: Project,
    list: UniformListScrollHandle,
    scroll: ScrollHandle,
    filter_scroll: ScrollHandle,
    /// The groups of filters that are open.
    open_filters: HashSet<String>,
    /// How many rows there were when more were asked for.
    asked_at: Option<(i64, usize)>,
    /// The row that was just added or removed. Prism looks for its versions first.
    waiting: Option<(i64, usize)>,
    /// Filters the versions of the game.
    version_query: SharedString,
    /// Whether the name of a new group is being typed.
    is_new_group: bool,
}

impl Browser {
    /// Whether a project fills the page instead of the list.
    fn shows_project(&self) -> bool {
        self.project.open || self.catalog.one_project
    }

    pub(crate) fn window_title(&self) -> SharedString {
        if self.catalog.creation.is_some() {
            "Add Instance".into()
        } else {
            format!("{} – {}", self.catalog.title, self.instance.1).into()
        }
    }

    fn rows(&self) -> &[ProjectRow] {
        self.catalog.list.as_ref().map_or(&[], |list| &list.rows)
    }
}

impl Launcher {
    pub fn set_catalog(&mut self, catalog: Catalog, cx: &mut Context<Self>) {
        let selection = &self.state.selection;
        let browser = self.browser.get_or_insert_with(|| {
            self.menu = None;
            Box::new(Browser {
                instance: (selection.icon.clone(), selection.name.clone()),
                open_filters: HashSet::from(["Loaders".to_owned()]),
                ..Browser::default()
            })
        });
        let serial = |catalog: &Catalog| catalog.list.as_ref().map(|list| list.serial);
        if browser.catalog.page != catalog.page || serial(&browser.catalog) != serial(&catalog) {
            browser.list.scroll_to_item(0, ScrollStrategy::Top);
            browser.asked_at = None;
        }
        browser.waiting = None;
        browser.catalog = catalog;
        cx.notify();
    }

    pub fn set_project(&mut self, project: Project, cx: &mut Context<Self>) {
        if let Some(browser) = &mut self.browser {
            if browser.project.name != project.name || !project.open {
                browser.scroll.set_offset(Default::default());
            }
            browser.project = project;
            cx.notify();
        }
    }

    /// Prism's dialog has closed.
    pub(crate) fn forget_catalog(&mut self) {
        self.browser = None;
        self.menu = None;
    }

    /// Whether files that are dropped are a modpack for the new instance.
    pub(crate) fn takes_modpacks(&self) -> bool {
        self.browser
            .as_ref()
            .is_some_and(|browser| browser.catalog.creation.is_some())
    }

    /// Goes from a project to the list, or asks Prism to close the dialog.
    pub(crate) fn leave_browser(&mut self, cx: &mut Context<Self>) {
        let Some(browser) = &mut self.browser else {
            return;
        };
        if browser.project.open && !browser.catalog.one_project {
            // The answer takes a moment.
            browser.project = Project::default();
            self.backend.browse("open", json!({ "index": -1 }));
            cx.notify();
        } else {
            self.backend.browse("cancel", json!({}));
        }
    }

    /// Closes the dialog without asking, because its window is gone.
    pub(crate) fn drop_browser(&mut self) {
        if self.browser.take().is_some() {
            self.backend.browse("cancel", json!({ "force": true }));
        }
    }

    pub(crate) fn browser_screen(
        &self,
        browser: &Browser,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let catalog = &browser.catalog;
        let is_choosing_game = catalog
            .creation
            .as_ref()
            .and_then(|creation| creation.game.as_ref());
        let title = if browser.shows_project() {
            browser.project.name.clone()
        } else {
            catalog
                .pages
                .iter()
                .find(|page| page.id == catalog.page)
                .map(|page| match page.id.as_str() {
                    "vanilla" => "New game".to_owned(),
                    "import" => "Import".to_owned(),
                    _ => page.name.clone(),
                })
                .unwrap_or_default()
        };
        // Another version of a mod is chosen without the list.
        let can_go_back = browser.project.open && !catalog.one_project;
        let toolbar = Toolbar::new("browser-toolbar")
            .when(can_go_back, |toolbar| {
                toolbar.child(
                    self.round_button("back", "Back", icons::BACK, 24.)
                        .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx))),
                )
            })
            .child(
                div()
                    .pl(px(if can_go_back { 4. } else { 16. }))
                    .max_w(px(300.))
                    .truncate()
                    .text_size(px(17.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .spacer();
        let toolbar = if browser.shows_project() || catalog.sorts.is_empty() {
            toolbar
        } else {
            toolbar.child(
                PopUpPicker::new(
                    "sort",
                    "Sort by",
                    catalog.sorts.clone(),
                    usize::try_from(catalog.sort).ok(),
                )
                .control_size(ControlSize::ExtraLarge)
                .on_change(cx.listener(|this, index: &usize, _, _| {
                    this.backend.browse("sort", json!({ "index": index }));
                })),
            )
        };
        let content = if browser.shows_project() {
            self.project(browser, window, cx)
        } else if let Some(game) = is_choosing_game {
            Self::game_choice(browser, game, cx)
        } else if let Some(creation) = catalog.creation.as_ref().filter(|it| it.is_import) {
            Self::import(creation, cx)
        } else {
            self.project_list(browser, cx)
        };
        let bar = match &catalog.creation {
            Some(creation) => Some(self.creation_bar(browser, creation, cx)),
            None => Self::download_bar(catalog, cx),
        };
        self.page_frame(
            self.browser_navigation(browser, cx),
            toolbar,
            content,
            bar,
            window,
        )
        .into_any_element()
    }

    fn browser_navigation(&self, browser: &Browser, cx: &Context<Self>) -> impl IntoElement {
        let catalog = &browser.catalog;
        let is_creation = catalog.creation.is_some();
        let header = if is_creation {
            div()
                .px(px(10.))
                .pb(px(14.))
                .text_size(px(20.))
                .line_height(px(25.))
                .font_weight(FontWeight::BOLD)
                .child("New instance")
        } else {
            let (icon, name) = &browser.instance;
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(8.))
                .pb(px(16.))
                .child(instance_icon(icon, px(40.)))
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
                                .child(catalog.title.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(theme::sidebar_secondary_text())
                                .child(name.clone()),
                        ),
                )
        };
        // The ones that aren't about modpacks go first.
        let is_own = |id: &str| matches!(id, "vanilla" | "import");
        let sources = |name: &'static str, is_listed: &dyn Fn(&str) -> bool| {
            let pages: Vec<_> = catalog
                .pages
                .iter()
                .filter(|page| is_listed(&page.id))
                .collect();
            let selected = pages.iter().position(|page| page.id == catalog.page);
            let ids: Vec<_> = pages.iter().map(|page| page.id.clone()).collect();
            pages
                .into_iter()
                .fold(navigation(name, selected), |list, page| {
                    match page.id.as_str() {
                        "vanilla" => list.item("New game", section_icon(icons::OVERVIEW)),
                        "import" => list.item("Import", section_icon(icons::FOLDER)),
                        "import_ftb" => list.item_with("From the FTB app", source_icon(&page.icon)),
                        _ => list.item_with(page.name.clone(), source_icon(&page.icon)),
                    }
                })
                .on_change(cx.listener(move |this, index: &usize, window, cx| {
                    this.focus(window, cx);
                    this.backend.browse("page", json!({ "text": ids[*index] }));
                }))
        };
        let caption = |title: &'static str| {
            div()
                .px(px(10.))
                .pt(px(14.))
                .pb(px(5.))
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::sidebar_secondary_text())
                .child(title)
        };
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_h_0()
            .px(px(10.))
            .child(header)
            .when(!catalog.one_project, |column| {
                column
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .flex_col()
                            .gap(px(2.))
                            .child(sources("sources", &|id| !is_creation || is_own(id)))
                            .when(is_creation, |list| {
                                list.child(caption("Modpacks"))
                                    .child(sources("modpacks", &|id| !is_own(id)))
                            }),
                    )
                    .when(
                        !browser.shows_project()
                            && (!catalog.filters.is_empty() || !catalog.game_versions.is_empty()),
                        |column| {
                            column.child(caption("Filters")).child(
                                div()
                                    .id("filters")
                                    .track_scroll(&browser.filter_scroll)
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .pb(px(16.))
                                    .when(!catalog.game_versions.is_empty(), |list| {
                                        list.child(Self::game_version_filter(catalog, cx))
                                    })
                                    .children(
                                        catalog
                                            .filters
                                            .iter()
                                            .map(|group| Self::filter_group(browser, group, cx)),
                                    ),
                            )
                        },
                    )
            })
    }

    fn game_version_filter(catalog: &Catalog, cx: &Context<Self>) -> impl IntoElement + use<> {
        let selected = catalog
            .game_versions
            .iter()
            .position(|version| *version == catalog.game_version)
            .map_or(0, |index| index + 1);
        let versions = catalog.game_versions.clone();
        div().px(px(6.)).pb(px(6.)).child(
            PopUpPicker::new(
                "game-version",
                "Minecraft version",
                std::iter::once("Any version".to_owned()).chain(
                    versions
                        .iter()
                        .map(|version| format!("Minecraft {version}")),
                ),
                selected,
            )
            .on_change(cx.listener(move |this, index: &usize, _, _| {
                let version = index.checked_sub(1).map_or("", |index| &versions[index]);
                this.backend
                    .browse("game-version", json!({ "text": version }));
            })),
        )
    }

    fn filter_group(browser: &Browser, group: &FilterGroup, cx: &Context<Self>) -> AnyElement {
        let options = group.options.iter().map(|option| {
            let (index, is_on) = (option.index, option.on);
            div()
                .id(SharedString::from(format!("filter-{index}")))
                .role(Role::CheckBox)
                .aria_label(option.title.clone())
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(26.))
                .px(px(10.))
                .rounded(px(8.))
                .text_size(px(12.5))
                .hover(|row| row.bg(theme::text().opacity(0.06)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, _| {
                    this.backend
                        .browse("filter", json!({ "index": index, "on": !is_on }));
                }))
                .child(checkbox(is_on))
                .child(div().flex_1().truncate().child(option.title.clone()))
        });
        if group.title.is_empty() {
            return div().py(px(4.)).children(options).into_any_element();
        }
        let is_open = browser.open_filters.contains(&group.title);
        let count = group.options.iter().filter(|option| option.on).count();
        let title = group.title.clone();
        div()
            .child(
                div()
                    .id(SharedString::from(format!("filters-{title}")))
                    .role(Role::Button)
                    .aria_label(title.clone())
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .pl(px(10.))
                    .pr(px(4.))
                    .rounded(px(8.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .hover(|row| row.bg(theme::text().opacity(0.06)))
                    .on_click(cx.listener({
                        let title = title.clone();
                        move |this, _: &ClickEvent, _, cx| {
                            if let Some(browser) = &mut this.browser {
                                if !browser.open_filters.remove(&title) {
                                    browser.open_filters.insert(title.clone());
                                }
                                cx.notify();
                            }
                        }
                    }))
                    .child(div().flex_1().truncate().child(title))
                    .when(count > 0 && !is_open, |row| {
                        row.child(badge(count.to_string(), theme::accent_icon().into()))
                    })
                    .child(
                        icon(
                            if is_open {
                                icons::DISCLOSURE
                            } else {
                                icons::DISCLOSURE_CLOSED
                            },
                            18.,
                        )
                        .color(theme::sidebar_secondary_text()),
                    ),
            )
            .when(is_open, |place| place.children(options))
            .into_any_element()
    }

    /// The projects that were found, below the field to search for others.
    fn project_list(&self, browser: &Browser, cx: &Context<Self>) -> AnyElement {
        let catalog = &browser.catalog;
        let Some(list) = &catalog.list else {
            return div().into_any_element();
        };
        let what = if catalog.kind.is_empty() {
            "modpacks"
        } else {
            &catalog.kind
        };
        let search = TextField::new(
            SharedString::from(format!("search-{}", catalog.page)),
            "Search",
            list.query.clone(),
        )
        .placeholder(format!("Search for {what}"))
        .symbol(icons::SEARCH)
        .control_size(ControlSize::ExtraLarge)
        .capsule()
        .on_change(cx.listener(|this, query: &SharedString, _, _| {
            this.backend.browse("search", json!({ "text": query }));
        }));
        let has_tools = !catalog.tabs.is_empty() || !catalog.buttons.is_empty();
        let tools = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .px(px(24.))
            .pb(px(10.))
            .when(!catalog.tabs.is_empty(), |row| {
                row.child(
                    SegmentedPicker::new(
                        "tabs",
                        catalog.tabs.clone(),
                        usize::try_from(catalog.tab).unwrap_or(0),
                    )
                    .on_change(cx.listener(|this, index: &usize, _, _| {
                        this.backend.browse("tab", json!({ "index": index }));
                    })),
                )
            })
            .children(catalog.buttons.iter().map(|button| {
                let id = button.id.clone();
                small_button(SharedString::from(id.clone()), button.title.clone())
                    .disabled(!button.enabled)
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.backend.browse("button", json!({ "text": id }));
                    }))
            }));

        let (serial, count) = (list.serial, list.rows.len());
        let results = if count > 0 {
            uniform_list(
                "projects",
                // The last row leaves space for the bar.
                count + 1,
                cx.processor(move |this, range: Range<usize>, _, cx| {
                    this.fetch_more(range.end);
                    let Some(browser) = &this.browser else {
                        return Vec::new();
                    };
                    let has_choice = browser.catalog.creation.is_none();
                    let is_loading = browser.catalog.list.as_ref().is_some_and(|it| it.loading);
                    range
                        .map(|index| match browser.rows().get(index) {
                            Some(row) => {
                                let is_waiting = browser.waiting == Some((serial, index));
                                Self::project_row(index, serial, row, has_choice, is_waiting, cx)
                                    .into_any_element()
                            }
                            None => div()
                                .h(px(68.))
                                .pt(px(10.))
                                .text_center()
                                .text_size(px(12.))
                                .text_color(theme::secondary_text())
                                .when(is_loading, |row| row.child("Loading more…"))
                                .into_any_element(),
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&browser.list)
            .size_full()
            .into_any_element()
        } else if list.loading {
            placeholder(icons::SEARCH, "Searching…", "").into_any_element()
        } else if list.query.is_empty() {
            placeholder(
                icons::CONTENT,
                "Nothing here",
                "There may be nothing that fits the filters, or no connection to the internet.",
            )
            .into_any_element()
        } else {
            placeholder(
                icons::SEARCH,
                "Nothing found",
                "Try other words, or fewer filters.",
            )
            .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(60.))
            .child(div().flex_none().px(px(24.)).pb(px(10.)).child(search))
            .when(has_tools, |column| column.child(tools))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    // What is shown is about to be replaced.
                    .when(list.loading && !list.more && count > 0, |place| {
                        place.opacity(0.6)
                    })
                    .child(results),
            )
            .into_any_element()
    }

    /// Asks for more projects when the end of the list comes into view.
    fn fetch_more(&mut self, end: usize) {
        let Some(browser) = &mut self.browser else {
            return;
        };
        let Some(list) = &browser.catalog.list else {
            return;
        };
        let state = (list.serial, list.rows.len());
        if list.more && !list.loading && end + 6 > state.1 && browser.asked_at != Some(state) {
            browser.asked_at = Some(state);
            self.backend.browse("more", json!({}));
        }
    }

    fn toggle_project(&mut self, serial: i64, index: usize, cx: &mut Context<Self>) {
        let Some(browser) = &mut self.browser else {
            return;
        };
        let row = (serial, index);
        browser.waiting = Some(row);
        self.backend
            .browse("toggle", json!({ "index": index, "serial": serial }));
        cx.notify();
        // There may be no version to download, and then nothing changes.
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(6)).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(browser) = &mut this.browser
                    && browser.waiting == Some(row)
                {
                    browser.waiting = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn project_row(
        index: usize,
        serial: i64,
        row: &ProjectRow,
        has_choice: bool,
        is_waiting: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_chosen = row.chosen != is_waiting;
        div().px(px(14.)).child(
            div()
                .id(("project", index))
                .role(Role::ListItem)
                .aria_label(row.name.clone())
                .flex()
                .items_center()
                .gap(px(13.))
                .w_full()
                .h(px(68.))
                .px(px(10.))
                .rounded(px(14.))
                .hover(|element| element.bg(theme::text().opacity(0.045)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.focus(window, cx);
                    this.backend
                        .browse("open", json!({ "index": index, "serial": serial }));
                }))
                .child(row_icon(&row.icon, icons::CONTENT, px(48.), false))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(13.5))
                                        .line_height(px(18.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(row.name.clone()),
                                )
                                .when(row.installed, |title| {
                                    title.child(badge("Installed", theme::accent_icon().into()))
                                }),
                        )
                        .child(
                            div()
                                .line_clamp(2)
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(theme::secondary_text())
                                .child(row.description.clone()),
                        ),
                )
                .when(has_choice, |element| {
                    element.child(
                        Button::icon(
                            ("choose", index),
                            if is_chosen { "Remove" } else { "Add" },
                            if is_chosen { icons::CHECK } else { icons::PLUS },
                        )
                        .symbol_font(px(16.), FontWeight::NORMAL)
                        .frame(px(32.), px(32.))
                        .border_shape(ButtonBorderShape::Circle)
                        .button_style(ButtonStyle::Custom(if is_chosen && !is_waiting {
                            accent_glass()
                        } else {
                            control_glass()
                        }))
                        .label_color(if is_chosen && !is_waiting {
                            Hsla::from(theme::on_accent())
                        } else {
                            theme::text()
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_project(serial, index, cx);
                        })),
                    )
                }),
        )
    }

    /// Everything about one project.
    fn project(&self, browser: &Browser, window: &Window, cx: &Context<Self>) -> AnyElement {
        let project = &browser.project;
        let catalog = &browser.catalog;
        let launcher = cx.entity();
        let on_link: LinkHandler = Rc::new(move |link, _, cx| {
            launcher.update(cx, |this, _| {
                this.backend.browse("link", json!({ "text": link }));
            });
        });
        let (facts, text) = facts(&project.name, &project.text);
        let width = f32::from(window.viewport_size().width - theme::SIDEBAR_WIDTH) - 48.;
        let is_loading = project.versions.is_empty();
        let can_choose_here = catalog.creation.is_none() && !catalog.one_project;
        let versions = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .pt(px(14.))
            .child(
                div().min_w_0().child(
                    PopUpPicker::new(
                        "project-version",
                        "Version",
                        project.versions.clone(),
                        usize::try_from(project.version).ok(),
                    )
                    .placeholder(if is_loading {
                        "Looking for versions…"
                    } else {
                        "Version"
                    })
                    .control_size(ControlSize::ExtraLarge)
                    .disabled(is_loading)
                    .on_change(cx.listener(|this, index: &usize, _, _| {
                        this.backend.browse("version", json!({ "index": index }));
                    })),
                ),
            )
            .when(can_choose_here, |row| {
                row.child(
                    Button::new("choose", if project.chosen { "Remove" } else { "Add" })
                        .symbol(if project.chosen {
                            icons::CLOSE
                        } else {
                            icons::PLUS
                        })
                        .button_style(ButtonStyle::Custom(if project.chosen {
                            control_glass()
                        } else {
                            accent_glass()
                        }))
                        .label_color(if project.chosen {
                            theme::text()
                        } else {
                            theme::on_accent().into()
                        })
                        .control_size(ControlSize::ExtraLarge)
                        .font(px(13.), FontWeight::SEMIBOLD)
                        .disabled(!project.can_choose)
                        .on_click(cx.listener(|this, _, _, _| {
                            this.backend.browse("choose", json!({}));
                        })),
                )
            })
            .when(catalog.one_project, |row| {
                row.child(accept_button(catalog, &catalog.accept, cx))
            });
        div()
            .id("project")
            .track_scroll(&browser.scroll)
            .size_full()
            .overflow_y_scroll()
            .pt(px(68.))
            .pb(px(90.))
            .px(px(24.))
            .child(
                div()
                    .flex()
                    .gap(px(18.))
                    .child(row_icon(&project.icon, icons::CONTENT, px(80.), false))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(22.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::BOLD)
                                    .line_clamp(2)
                                    .child(project.name.clone()),
                            )
                            .when(!facts.authors.is_empty(), |text| {
                                text.child(
                                    div()
                                        .truncate()
                                        .text_size(px(13.))
                                        .line_height(px(18.))
                                        .text_color(theme::secondary_text())
                                        .child(facts.authors.clone()),
                                )
                            })
                            .child(versions),
                    ),
            )
            .when(!facts.links.is_empty(), |page| {
                page.child(
                    div().flex().flex_wrap().gap(px(6.)).pt(px(16.)).children(
                        facts
                            .links
                            .iter()
                            .enumerate()
                            .map(|(index, (title, link))| {
                                let (link, on_link) = (link.clone(), on_link.clone());
                                Button::new(("link", index), title.clone())
                                    .button_style(ButtonStyle::Custom(control_glass()))
                                    .font(px(11.5), FontWeight::MEDIUM)
                                    .label_color(theme::text().opacity(0.85))
                                    .on_click(move |_, window, cx| on_link(&link, window, cx))
                            }),
                    ),
                )
            })
            .children(facts.notes.iter().map(|text| {
                div()
                    .flex()
                    .gap(px(8.))
                    .mt(px(14.))
                    .p(px(12.))
                    .rounded(px(12.))
                    .bg(Hsla::from(theme::warning()).opacity(0.12))
                    .text_size(px(12.5))
                    .line_height(px(17.))
                    .child(icon(icons::WARNING, 18.).color(theme::warning()))
                    .child(div().flex_1().min_w_0().child(text.clone()))
            }))
            .child(
                div()
                    .mt(px(20.))
                    .pt(px(18.))
                    .border_t_1()
                    .border_color(theme::card_line())
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(theme::text().opacity(0.78))
                    .children(rich_text("description", text, width, &on_link)),
            )
            .into_any_element()
    }

    /// What was chosen, and the button to download it.
    fn download_bar(catalog: &Catalog, cx: &Context<Self>) -> Option<AnyElement> {
        if catalog.chosen.is_empty() || catalog.one_project {
            return None;
        }
        Some(
            div()
                .id("download-bar")
                .flex()
                .items_center()
                .gap(px(14.))
                // The button stays in place when more is chosen.
                .w(px(430.))
                .mx(px(18.))
                .h(px(52.))
                .pl(px(20.))
                .pr(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("{} to download", catalog.chosen.len())),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .line_height(px(15.))
                                .text_color(theme::sidebar_secondary_text())
                                .child(catalog.chosen.join(", ")),
                        ),
                )
                .child(accept_button(catalog, "Review…", cx))
                .occlude()
                .glass_effect("download-glass", Glass::regular(), GlassShape::Capsule)
                .into_any_element(),
        )
    }

    /// What the new instance is called and where it goes, whatever it is made from.
    fn creation_bar(
        &self,
        browser: &Browser,
        creation: &Creation,
        cx: &Context<Self>,
    ) -> AnyElement {
        let mut groups = creation.groups.clone();
        if !creation.group.is_empty() && !groups.contains(&creation.group) {
            groups.push(creation.group.clone());
        }
        let selected = groups
            .iter()
            .position(|group| *group == creation.group)
            .map_or(0, |index| index + 1);
        let group = if browser.is_new_group {
            div()
                .w(px(130.))
                .child(
                    TextField::new("new-group", "New group", "")
                        .placeholder("New group")
                        .control_size(ControlSize::ExtraLarge)
                        .focused()
                        .on_commit(cx.listener(|this, name: &SharedString, _, cx| {
                            if let Some(browser) = &mut this.browser {
                                browser.is_new_group = false;
                                this.backend.browse("group", json!({ "text": name.trim() }));
                                cx.notify();
                            }
                        })),
                )
                .into_any_element()
        } else {
            let names = std::iter::once(NO_GROUP.to_owned())
                .chain(groups.iter().cloned())
                .chain(["New group…".to_owned()]);
            div()
                .min_w_0()
                .max_w(px(150.))
                .child(
                    PopUpPicker::new("group", "Group", names, selected)
                        .control_size(ControlSize::ExtraLarge)
                        .on_change(cx.listener(move |this, index: &usize, _, cx| {
                            if *index > groups.len() {
                                if let Some(browser) = &mut this.browser {
                                    browser.is_new_group = true;
                                }
                            } else {
                                let group = index.checked_sub(1).map_or("", |index| &groups[index]);
                                this.backend.browse("group", json!({ "text": group }));
                            }
                            cx.notify();
                        })),
                )
                .into_any_element()
        };
        let picture = if creation.icon.is_empty() {
            icon(icons::ADD, 26.).into_any_element()
        } else {
            picture(&creation.icon, px(34.), px(34.))
        };
        div()
            .id("creation-bar")
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.))
            .mx(px(18.))
            .h(px(56.))
            .px(px(10.))
            .child(
                div()
                    .id("creation-icon")
                    .role(Role::Button)
                    .aria_label("Change icon")
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(40.))
                    .rounded(px(12.))
                    .overflow_hidden()
                    .hover(|place| place.bg(theme::text().opacity(0.1)))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, _| {
                        this.backend.browse("icon", json!({}));
                    }))
                    .child(picture),
            )
            .child(
                div().flex_1().min_w(px(90.)).child(
                    TextField::new("instance-name", "Name", creation.name.clone())
                        .placeholder(if creation.suggestion.is_empty() {
                            "Name".to_owned()
                        } else {
                            creation.suggestion.clone()
                        })
                        .control_size(ControlSize::ExtraLarge)
                        .on_change(cx.listener(|this, name: &SharedString, _, _| {
                            this.backend.browse("name", json!({ "text": name }));
                        })),
                ),
            )
            .child(group)
            .child(accept_button(&browser.catalog, "Create", cx))
            .occlude()
            .glass_effect(
                "creation-glass",
                Glass::regular(),
                GlassShape::RoundedRectangle(px(22.)),
            )
            .into_any_element()
    }

    /// The version of the game, and what loads its mods.
    fn game_choice(browser: &Browser, game: &GameChoice, cx: &Context<Self>) -> AnyElement {
        let query = browser.version_query.to_lowercase();
        let selected = usize::try_from(game.minecraft.selected).ok();
        let versions: Rc<Vec<_>> = Rc::new(
            game.minecraft
                .versions
                .iter()
                .enumerate()
                .filter(|(_, version)| version.id.to_lowercase().contains(&query))
                .map(|(index, version)| (version.clone(), Some(index) == selected))
                .collect(),
        );
        let list = if versions.is_empty() {
            if game.minecraft.loading {
                placeholder(icons::OVERVIEW, "Looking for versions…", "")
            } else {
                placeholder(
                    icons::OVERVIEW,
                    "No versions",
                    "None fit the search, or there is no connection to the internet.",
                )
            }
            .into_any_element()
        } else {
            uniform_list("versions", versions.len(), {
                let launcher = cx.entity();
                move |range: Range<usize>, _: &mut Window, _: &mut App| {
                    range
                        .map(|index| {
                            let (version, is_selected) = &versions[index];
                            let is_selected = *is_selected;
                            let (id, launcher) = (version.id.clone(), launcher.clone());
                            version_row(index, version, is_selected)
                                .on_click(move |_, _, cx| {
                                    launcher.update(cx, |this, _| {
                                        this.backend.browse("game", json!({ "text": id }));
                                    });
                                })
                                .when(version.recommended, |row| {
                                    row.child(badge("Latest", theme::accent_icon().into()))
                                })
                                .when(is_selected, |row| {
                                    row.child(icon(icons::CHECK, 18.).color(theme::accent_icon()))
                                })
                        })
                        .collect::<Vec<_>>()
                }
            })
            .track_scroll(&browser.list)
            .size_full()
            .into_any_element()
        };

        let has_loader = game
            .loaders
            .iter()
            .any(|loader| loader.on && loader.id != "noneFilter");
        let names: Vec<_> = game
            .loader
            .versions
            .iter()
            .map(|version| {
                if version.recommended {
                    format!("{} (recommended)", version.id)
                } else {
                    version.id.clone()
                }
            })
            .collect();
        let ids: Vec<_> = game
            .loader
            .versions
            .iter()
            .map(|version| version.id.clone())
            .collect();
        let loader = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .p(px(10.))
            .children(game.loaders.iter().map(|loader| {
                let id = loader.id.clone();
                chip(loader).on_click(cx.listener(move |this, _, _, _| {
                    this.backend.browse("loader", json!({ "text": id }));
                }))
            }));
        div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(64.))
            .pb(px(92.))
            .px(px(24.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .pb(px(10.))
                    .child(
                        div().flex_1().min_w(px(130.)).mr(px(4.)).child(
                            TextField::new(
                                "version-search",
                                "Search versions",
                                browser.version_query.clone(),
                            )
                            .placeholder("Search versions")
                            .symbol(icons::SEARCH)
                            .capsule()
                            .on_change(cx.listener(
                                |this, query: &SharedString, _, cx| {
                                    if let Some(browser) = &mut this.browser {
                                        browser.version_query = query.clone();
                                        browser.list.scroll_to_item(0, ScrollStrategy::Top);
                                        cx.notify();
                                    }
                                },
                            )),
                        ),
                    )
                    .children(game.kinds.iter().map(|kind| {
                        let (id, is_on) = (kind.id.clone(), kind.on);
                        chip(kind).on_click(cx.listener(move |this, _, _, _| {
                            this.backend
                                .browse("kind", json!({ "text": id, "on": !is_on }));
                        }))
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .mb(px(18.))
                    .p(px(4.))
                    .rounded(px(14.))
                    .bg(theme::card())
                    .child(list),
            )
            .child(heading("Mod loader").flex_none())
            .child(
                card([
                    loader.into_any_element(),
                    crate::page::labeled(
                        "Version",
                        "",
                        PopUpPicker::new(
                            "loader-version",
                            "Version of the mod loader",
                            names,
                            usize::try_from(game.loader.selected).ok(),
                        )
                        .placeholder(if !has_loader {
                            "Choose a mod loader to use mods"
                        } else if game.loader.loading {
                            "Looking for versions…"
                        } else if !ids.is_empty() {
                            "Choose a version"
                        } else {
                            "None for this version of Minecraft"
                        })
                        .disabled(!has_loader || ids.is_empty())
                        .on_change(cx.listener(
                            move |this, index: &usize, _, _| {
                                this.backend
                                    .browse("loader-version", json!({ "text": ids[*index] }));
                            },
                        )),
                    )
                    .into_any_element(),
                ])
                .flex_none(),
            )
            .into_any_element()
    }

    /// Makes an instance from a file or an address.
    fn import(creation: &Creation, cx: &Context<Self>) -> AnyElement {
        div()
            .size_full()
            .pt(px(72.))
            .px(px(24.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .py(px(38.))
                    .rounded(px(20.))
                    .border_1()
                    .border_dashed()
                    .border_color(theme::text().opacity(0.2))
                    .bg(theme::text().opacity(0.025))
                    .text_center()
                    .child(icon(icons::DOWNLOAD, 44.).color(theme::accent_icon()))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Drop a modpack here"),
                    )
                    .child(
                        div()
                            .pb(px(12.))
                            .text_size(px(12.5))
                            .text_color(theme::secondary_text())
                            .child("A .zip or .mrpack file"),
                    )
                    .child(small_button("modpackBtn", "Choose a file…").on_click(cx.listener(
                        |this, _, _, _| {
                            this.backend.browse("button", json!({ "text": "modpackBtn" }));
                        },
                    ))),
            )
            .child(div().h(px(22.)))
            .child(heading("File or address"))
            .child(
                TextField::new("modpack-path", "File or address", creation.path.clone())
                    .placeholder("https://")
                    .control_size(ControlSize::ExtraLarge)
                    .on_change(cx.listener(|this, path: &SharedString, _, _| {
                        this.backend.browse("path", json!({ "text": path.trim() }));
                    })),
            )
            .child(note(
                "Works with packs from Modrinth, CurseForge and Technic, and with instances that were exported from Prism Launcher or MultiMC.",
            ))
            .into_any_element()
    }
}

/// The button that finishes the dialog.
fn accept_button(catalog: &Catalog, title: &str, cx: &Context<Launcher>) -> Button {
    Button::new("accept", title.to_owned())
        .button_style(ButtonStyle::Custom(accent_glass()))
        .control_size(ControlSize::ExtraLarge)
        .font(px(13.), FontWeight::SEMIBOLD)
        .label_color(theme::on_accent())
        .disabled(!catalog.can_accept)
        .on_click(cx.listener(|this, _, window, cx| {
            // A field that is being edited saves first.
            this.focus(window, cx);
            cx.on_next_frame(window, |this, _, _| {
                this.backend.browse("accept", json!({}));
            });
            cx.notify();
        }))
}

/// One of several things that can be on.
fn chip(switch: &Switch) -> Button {
    Button::new(SharedString::from(switch.id.clone()), switch.title.clone())
        .button_style(ButtonStyle::Custom(if switch.on {
            accent_glass()
        } else {
            control_glass()
        }))
        .control_size(ControlSize::Large)
        .font(px(12.), FontWeight::MEDIUM)
        .label_color(if switch.on {
            Hsla::from(theme::on_accent())
        } else {
            theme::text().opacity(0.85)
        })
}

/// The logo of a website.
fn source_icon(path: &str) -> AnyElement {
    let side = px(21.);
    let place = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(side);
    if path.is_empty() {
        let symbol: Symbol = icons::NETWORK;
        place.child(icon(symbol, 21.)).into_any_element()
    } else {
        place
            .child(picture(path, px(17.), px(17.)))
            .into_any_element()
    }
}

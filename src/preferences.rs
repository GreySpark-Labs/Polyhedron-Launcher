//! Prism's own settings, in a window of their own.

use crate::{
    catalog::Section,
    form::Scope,
    icons,
    page::{card, heading, navigation, note, placeholder, section_icon, small_button},
    theme,
    view::{Launcher, Screen},
};
use havasu_ui::{
    gpui::{AnyElement, ScrollHandle},
    prelude::*,
};
use std::rc::Rc;

/// What the settings show.
pub struct SettingsScreen {
    pub(crate) section: Section,
    pub(crate) query: SharedString,
    scroll: ScrollHandle,
}

impl Launcher {
    /// Shows the settings. Prism calls the sections by the names of its own pages.
    pub fn show_settings(&mut self, section: &str, cx: &mut Context<Self>) {
        let section = match section {
            "accounts" => Section::Accounts,
            "java-settings" => Section::Java,
            "appearance-settings" | "language-settings" => Section::Appearance,
            "minecraft-settings" => Section::Game,
            "proxy-settings" | "apis" => Section::Network,
            "external-tools" => Section::Advanced,
            _ => Section::General,
        };
        if !matches!(self.screen, Screen::Settings(_)) {
            self.backend.watch_settings(true);
            self.screen = Screen::Settings(SettingsScreen {
                section,
                query: SharedString::default(),
                scroll: ScrollHandle::new(),
            });
        }
        self.show_section(section, cx);
    }

    fn show_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if let Screen::Settings(screen) = &mut self.screen {
            screen.section = section;
            screen.query = SharedString::default();
            screen.scroll.set_offset(Default::default());
        }
        match section {
            Section::Accounts => self.open_page("accounts"),
            Section::Java => self.open_page("java-settings"),
            _ => {}
        }
        cx.notify();
    }

    pub(crate) fn settings_screen(
        &self,
        screen: &SettingsScreen,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let is_searching = !screen.query.trim().is_empty();
        let selected = Section::ALL
            .iter()
            .position(|section| !is_searching && *section == screen.section);
        let sections = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(10.))
            .child(div().pb(px(12.)).child(self.search_field(
                "settings-search",
                "Search settings",
                &screen.query,
                |this, query, _| {
                    if let Screen::Settings(screen) = &mut this.screen {
                        screen.query = query;
                        screen.scroll.set_offset(Default::default());
                    }
                },
                cx,
            )))
            .child(
                Section::ALL
                    .into_iter()
                    .fold(navigation("sections", selected), |list, section| {
                        list.item(section.title(), section_icon(section.symbol()))
                    })
                    .on_change(cx.listener(|this, index: &usize, _, cx| {
                        this.show_section(Section::ALL[*index], cx);
                    })),
            );
        let title = if is_searching {
            "Results"
        } else {
            screen.section.title()
        };
        let content = if is_searching {
            self.settings_results(&screen.query, cx)
        } else {
            self.settings_section(screen.section, cx)
        };
        let bar = (!is_searching && screen.section == Section::Accounts)
            .then(|| self.selection_bar("accounts", cx))
            .flatten();
        self.page_frame(
            sections,
            Self::page_toolbar(title),
            div()
                .id("settings")
                .track_scroll(&screen.scroll)
                .size_full()
                .overflow_y_scroll()
                .pt(px(68.))
                .pb(px(30.))
                .px(px(24.))
                .children(content),
            bar,
            window,
        )
        .into_any_element()
    }

    fn settings_section(&self, section: Section, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut content = Vec::new();
        if section == Section::Accounts {
            content.push(self.accounts(cx));
        }
        content.extend(
            section
                .groups()
                .iter()
                .filter_map(|group| self.settings_group(Scope::Launcher, group, cx)),
        );
        if section == Section::Java {
            content.push(self.managed_java(cx));
        }
        content
    }

    /// Everything that matches a search, under the names of the sections.
    fn settings_results(&self, query: &str, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut results = Vec::new();
        for section in Section::ALL {
            let rows: Vec<_> = section
                .groups()
                .iter()
                .flat_map(|group| group.rows.iter().map(move |setting| (group, setting)))
                .filter(|(group, setting)| {
                    setting.is_shown(false)
                        && setting
                            .control
                            .keys()
                            .iter()
                            .all(|key| self.preferences.values.contains_key(*key))
                        && (setting.matches(query)
                            || group
                                .title
                                .to_lowercase()
                                .contains(&query.trim().to_lowercase()))
                })
                .map(|(_, setting)| self.setting(Scope::Launcher, setting, cx))
                .collect();
            if !rows.is_empty() {
                results.push(
                    div()
                        .pb(px(22.))
                        .child(heading(section.title()))
                        .child(card(rows))
                        .into_any_element(),
                );
            }
        }
        if results.is_empty() {
            results.push(
                div()
                    .h(px(420.))
                    .child(placeholder(
                        icons::SEARCH,
                        "No settings found",
                        "Try another word, or look through the sections on the left.",
                    ))
                    .into_any_element(),
            );
        }
        results
    }

    fn accounts(&self, cx: &Context<Self>) -> AnyElement {
        let list = self.page("accounts");
        let visible = Rc::new(list.rows.iter().map(|row| row.key.clone()).collect());
        let button = |action: &'static str, title: &'static str| {
            small_button(action, title)
                .disabled(!self.can_act("accounts", action))
                .on_click(cx.listener(move |this, _, _, _| this.backend.act("accounts", action)))
        };
        // Prism leaves this one out if it can't sign in to Microsoft.
        let has_microsoft = list.actions.contains_key("actionAddMicrosoft");
        let rows = list.rows.iter().map(|row| {
            let trailing = row
                .checked
                .then(|| crate::page::badge("Default", theme::accent_icon().into()));
            self.list_row(
                "accounts",
                row,
                icons::PERSON,
                &visible,
                div().children(trailing),
                cx,
            )
            .into_any_element()
        });
        div()
            .pb(px(70.))
            .child(heading("Your accounts"))
            .map(|view| {
                if list.rows.is_empty() {
                    view.child(card([div()
                        .h(px(170.))
                        .child(placeholder(
                            icons::ACCOUNTS,
                            "No accounts yet",
                            "Add the Microsoft account that you bought Minecraft with.",
                        ))
                        .into_any_element()]))
                } else {
                    view.child(card([div().p(px(4.)).children(rows).into_any_element()]))
                }
            })
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .pt(px(12.))
                    .when(has_microsoft, |row| {
                        row.child(
                            button("actionAddMicrosoft", "Add Microsoft account…")
                                .button_style(ButtonStyle::Custom(crate::library::accent_glass()))
                                .label_color(theme::on_accent()),
                        )
                    })
                    .child(button("actionAddOffline", "Add offline account…").label_color(theme::text()))
                    .child(button("actionNoDefault", "Ask each time")),
            )
            .child(note(
                "The default account is the one you play with, unless an instance has its own. Offline accounts need a Microsoft account that owns the game.",
            ))
            .into_any_element()
    }

    /// The versions of Java that Prism downloaded.
    fn managed_java(&self, cx: &Context<Self>) -> AnyElement {
        let list = self.page("java-settings");
        let rows = list.rows.iter().map(|row| {
            let key = row.key.clone();
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(52.))
                .px(px(14.))
                .child(crate::page::row_icon("", icons::JAVA, px(32.), false))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .child(format!("{} ({})", row.name, row.version))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(theme::secondary_text())
                                .child(row.file.clone()),
                        ),
                )
                .child(
                    small_button(SharedString::from(format!("remove-java-{key}")), "Remove…")
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.backend
                                .act_on("java-settings", "removeJavaButton", &key);
                        })),
                )
                .into_any_element()
        });
        div()
            .child(heading("Downloaded Java versions"))
            .map(|view| {
                if list.rows.is_empty() {
                    view.child(card([div()
                        .px(px(14.))
                        .py(px(13.))
                        .text_size(px(13.))
                        .text_color(theme::secondary_text())
                        .child("None yet.")
                        .into_any_element()]))
                } else {
                    view.child(card(rows))
                }
            })
            .child(div().pt(px(12.)).flex().child(
                small_button("download-java", "Download Java…").on_click(cx.listener(
                    |this, _, _, _| {
                        this.backend.act("java-settings", "downloadJavaButton");
                    },
                )),
            ))
            .into_any_element()
    }
}

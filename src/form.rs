//! Shows the settings of the [catalog](crate::catalog), and changes them.

use crate::{
    backend::Choice,
    catalog::{Control, Group, Hint, Setting},
    icons::{self, icon},
    look::{APPEARANCES, Accent, Look},
    page::{card, heading, labeled, note, small_button},
    theme,
    view::{Launcher, Screen},
};
use havasu_ui::{
    gpui::{AnyElement, ClickEvent, Role, TextAlign, Toggled},
    prelude::*,
};
use serde_json::{Map, Value, json};

/// Whose settings they are.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    Launcher,
    /// The instance that is being edited.
    Instance,
}

const FIELD_WIDTH: f32 = 216.;

impl Launcher {
    /// The id of the instance that is being edited, or nothing for Prism's own settings.
    fn scope_id(&self, scope: Scope) -> &str {
        match (&self.screen, scope) {
            (Screen::Instance(screen), Scope::Instance) => &screen.id,
            _ => "",
        }
    }

    fn value(&self, scope: Scope, key: &str) -> &Value {
        let values = match (&self.screen, scope) {
            (Screen::Instance(screen), Scope::Instance) => &screen.details.values,
            _ => &self.preferences.values,
        };
        values.get(key).unwrap_or(&Value::Null)
    }

    fn is_on(&self, scope: Scope, key: &str) -> bool {
        self.value(scope, key).as_bool().unwrap_or(false)
    }

    fn text(&self, scope: Scope, key: &str) -> String {
        match self.value(scope, key) {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        }
    }

    fn number(&self, scope: Scope, key: &str) -> i64 {
        self.value(scope, key).as_i64().unwrap_or(0)
    }

    /// Changes a setting. The new value shows right away.
    fn set(&mut self, scope: Scope, key: &str, value: Value, cx: &mut Context<Self>) {
        if *self.value(scope, key) == value {
            return;
        }
        let id = self.scope_id(scope).to_owned();
        if key == "TheCat" {
            // Prism's main window has a button for this, which has to agree.
            self.backend.trigger("actionCAT");
        } else {
            self.backend.set(&id, key, &value);
        }
        self.remember(scope, key, value.clone());
        // The game can't start with less than it may use at most.
        let (least, most) = ("MinMemAlloc", "MaxMemAlloc");
        let new = value.as_i64().unwrap_or(0);
        if key == least && new > self.number(scope, most) {
            self.set(scope, most, value, cx);
        } else if key == most && new < self.number(scope, least) {
            self.set(scope, least, value, cx);
        }
        cx.notify();
    }

    fn remember(&mut self, scope: Scope, key: &str, value: Value) {
        let values = match (&mut self.screen, scope) {
            (Screen::Instance(screen), Scope::Instance) => &mut screen.details.values,
            _ => &mut self.preferences.values,
        };
        values.insert(key.to_owned(), value);
    }

    /// Whether what this setting depends on is chosen.
    fn is_needed(&self, scope: Scope, setting: &Setting) -> bool {
        setting
            .needs
            .is_none_or(|key| match self.value(scope, key) {
                Value::Bool(is_on) => *is_on,
                Value::String(proxy) => matches!(proxy.as_str(), "SOCKS5" | "HTTP"),
                _ => false,
            })
    }

    fn exists(&self, scope: Scope, setting: &'static Setting) -> bool {
        setting.is_shown(scope == Scope::Instance)
            // Settings that Prism doesn't have on this system, such as those of its updater.
            && setting
                .control
                .keys()
                .iter()
                .all(|key| !self.value(scope, key).is_null())
    }

    /// A card with settings, or nothing if this system has none of them.
    pub(crate) fn settings_group(
        &self,
        scope: Scope,
        group: &'static Group,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let rows: Vec<_> = group
            .rows
            .iter()
            .filter(|setting| self.exists(scope, setting))
            .collect();
        if rows.is_empty() {
            return None;
        }
        let has_gate = scope == Scope::Instance && !group.gates.is_empty();
        let is_open = !has_gate || self.is_on(scope, group.gates[0]);
        let gate = has_gate.then(|| {
            labeled(
                group.title,
                if is_open {
                    "Only for this instance."
                } else {
                    "Same as in the launcher’s settings."
                },
                Toggle::new(group.gates[0], group.title, is_open).on_change(cx.listener(
                    move |this, is_on: &bool, _, cx| this.set_override(group, *is_on, cx),
                )),
            )
            .into_any_element()
        });
        let settings = is_open
            .then(|| {
                rows.into_iter()
                    .map(|setting| self.setting(scope, setting, cx))
            })
            .into_iter()
            .flatten();
        Some(
            div()
                .flex()
                .flex_col()
                .pb(px(if has_gate { 12. } else { 22. }))
                .when(!has_gate, |group_view| {
                    group_view.child(heading(group.title))
                })
                .child(card(gate.into_iter().chain(settings)))
                .when(is_open && !group.note.is_empty(), |group_view| {
                    group_view.child(note(group.note))
                })
                .into_any_element(),
        )
    }

    fn set_override(&mut self, group: &'static Group, is_on: bool, cx: &mut Context<Self>) {
        let keys: Vec<_> = group
            .rows
            .iter()
            .filter(|setting| setting.is_shown(true))
            .flat_map(|setting| setting.control.keys())
            .copied()
            .collect();
        let id = self.scope_id(Scope::Instance).to_owned();
        self.backend.set_override(&id, group.gates, &keys, is_on);
        for gate in group.gates {
            self.remember(Scope::Instance, gate, json!(is_on));
        }
        cx.notify();
    }

    /// One setting, as a row of a card.
    pub(crate) fn setting(
        &self,
        scope: Scope,
        setting: &'static Setting,
        cx: &Context<Self>,
    ) -> AnyElement {
        let is_enabled = self.is_needed(scope, setting);
        let row = match &setting.control {
            Control::Code(key, hint) => stacked(
                setting,
                self.text_field(scope, setting.title, key, SharedString::from(*hint), cx)
                    .font_family(monospace())
                    .disabled(!is_enabled),
            ),
            Control::Variables(key) => self.variables(scope, key, cx),
            control => labeled(
                setting.title,
                setting.detail,
                self.control(scope, setting, control, is_enabled, cx),
            ),
        };
        row.when(!is_enabled, |row| row.opacity(0.4))
            .into_any_element()
    }

    fn control(
        &self,
        scope: Scope,
        setting: &'static Setting,
        control: &'static Control,
        is_enabled: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let title = setting.title;
        let id = |key: &str| SharedString::from(format!("{}/{key}", self.scope_id(scope)));
        let toggle = |key: &'static str, is_inverted: bool| {
            let is_on = self.is_on(scope, key) != is_inverted;
            Toggle::new(id(key), title, is_on)
                .when(is_enabled, |toggle| {
                    toggle.on_change(cx.listener(move |this, is_on: &bool, _, cx| {
                        this.set(scope, key, json!(*is_on != is_inverted), cx);
                    }))
                })
                .into_any_element()
        };
        match control {
            Control::Toggle(key) => toggle(key, false),
            Control::Inverted(key) => toggle(key, true),
            Control::Number {
                key,
                range: (least, most),
                step,
                unit,
            } => self
                .stepper(scope, title, key, *least, *most, *step, unit, cx)
                .disabled(!is_enabled)
                .into_any_element(),
            Control::Memory(key) => {
                let value = self.number(scope, key);
                let most = self.preferences.choices.memory.max(value).max(2048);
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        // This is what gives way in a small window.
                        div().w(px(150.)).min_w(px(60.)).child(
                            Slider::new(id("memory-slider"), title, value as f32)
                                .range(512. ..=most as f32)
                                .on_change(cx.listener(move |this, value: &f32, _, cx| {
                                    let rounded = (f64::from(*value) / 256.).round() as i64 * 256;
                                    this.set(scope, key, json!(rounded), cx);
                                })),
                        ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .child(self.stepper(scope, title, key, 8, 1_048_576, 512, "MB", cx)),
                    )
                    .into_any_element()
            }
            Control::Percent(key) => div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div().w(px(170.)).child(
                        Slider::new(id(key), title, self.number(scope, key) as f32)
                            .range(0. ..=100.)
                            .when(is_enabled, |slider| {
                                slider.on_change(cx.listener(move |this, value: &f32, _, cx| {
                                    this.set(scope, key, json!(value.round() as i64), cx);
                                }))
                            }),
                    ),
                )
                .child(
                    div()
                        .w(px(42.))
                        .whitespace_nowrap()
                        .text_size(px(12.5))
                        .text_align(TextAlign::Right)
                        .text_color(theme::secondary_text())
                        .child(format!("{} %", self.number(scope, key))),
                )
                .into_any_element(),
            Control::Text(key, hint) => div()
                .w(px(FIELD_WIDTH))
                .child(
                    self.text_field(scope, title, key, self.hint(scope, hint), cx)
                        .disabled(!is_enabled),
                )
                .into_any_element(),
            Control::Secret(key) => div()
                .w(px(FIELD_WIDTH))
                .child(
                    self.text_field(scope, title, key, "None".into(), cx)
                        .secure(true)
                        .disabled(!is_enabled),
                )
                .into_any_element(),
            Control::Path {
                key,
                hint,
                page,
                button,
            } => div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().w(px(FIELD_WIDTH)).child(self.text_field(
                    scope,
                    title,
                    key,
                    self.hint(scope, hint),
                    cx,
                )))
                .child(self.press_button(scope, "Choose…", page, button, cx))
                .into_any_element(),
            Control::Buttons(page, buttons) => div()
                .flex()
                .gap(px(8.))
                .children(
                    buttons
                        .iter()
                        .map(|(title, button)| self.press_button(scope, title, page, button, cx)),
                )
                .into_any_element(),
            Control::Choice(key, options) => {
                let options = options
                    .iter()
                    .map(|(id, name)| ((*id).to_owned(), (*name).to_owned()))
                    .collect();
                self.choice(scope, title, key, options, is_enabled, cx)
            }
            Control::ChoiceOf(key, list) => {
                let options = list(&self.preferences.choices)
                    .iter()
                    .map(|choice| (choice.id.clone(), choice.name.clone()))
                    .collect();
                self.choice(scope, title, key, options, is_enabled, cx)
            }
            Control::Appearance => Self::appearance_choice(cx),
            Control::Accent => Self::accent_choice(cx),
            Control::Account => self.account_choice(cx),
            Control::QuickPlay => self.quick_play(cx),
            // These have the whole width.
            Control::Code(..) | Control::Variables(_) => div().into_any_element(),
        }
    }

    #[expect(clippy::too_many_arguments, reason = "they are all about one number")]
    fn stepper(
        &self,
        scope: Scope,
        title: &'static str,
        key: &'static str,
        least: i64,
        most: i64,
        step: i64,
        unit: &'static str,
        cx: &Context<Self>,
    ) -> Stepper {
        let id = SharedString::from(format!("{}/{key}", self.scope_id(scope)));
        Stepper::new(id, title, self.number(scope, key))
            .range(least..=most)
            .step(step)
            .when(!unit.is_empty(), |stepper| stepper.unit(unit))
            .on_change(cx.listener(move |this, value: &i64, _, cx| {
                this.set(scope, key, json!(value), cx);
            }))
    }

    fn text_field(
        &self,
        scope: Scope,
        title: &'static str,
        key: &'static str,
        hint: SharedString,
        cx: &Context<Self>,
    ) -> TextField {
        let id = SharedString::from(format!("{}/{key}", self.scope_id(scope)));
        TextField::new(id, title, self.text(scope, key))
            .placeholder(hint)
            .on_commit(cx.listener(move |this, text: &SharedString, _, cx| {
                this.set(scope, key, json!(text.trim()), cx);
            }))
    }

    fn hint(&self, scope: Scope, hint: &Hint) -> SharedString {
        let choices = &self.preferences.choices;
        match hint {
            Hint::Fixed(text) => (*text).into(),
            Hint::Of(find) => find(choices).to_owned().into(),
            Hint::PasteService => {
                let service = self.text(scope, "PastebinType");
                choices
                    .paste_services
                    .iter()
                    .find(|choice| choice.id == service)
                    .map(|choice| choice.address.clone().into())
                    .unwrap_or_default()
            }
        }
    }

    fn press_button(
        &self,
        scope: Scope,
        title: &'static str,
        page: &'static str,
        button: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        small_button(button, title).on_click(cx.listener(move |this, _, _, _| {
            let id = this.scope_id(scope).to_owned();
            this.backend.press(&id, page, button);
        }))
    }

    fn choice(
        &self,
        scope: Scope,
        title: &'static str,
        key: &'static str,
        options: Vec<(String, String)>,
        is_enabled: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let current = self.text(scope, key);
        let selected = options.iter().position(|(id, _)| *id == current);
        let (ids, names): (Vec<_>, Vec<_>) = options.into_iter().unzip();
        PopUpPicker::new(key, title, names, selected)
            // It may be something that was removed since.
            .placeholder(current)
            .control_size(ControlSize::Large)
            .disabled(!is_enabled)
            .on_change(cx.listener(move |this, index: &usize, _, cx| {
                let id = &ids[*index];
                let value = if this.value(scope, key).is_number() {
                    json!(id.parse::<i64>().unwrap_or_default())
                } else {
                    json!(id)
                };
                this.set(scope, key, value, cx);
            }))
            .into_any_element()
    }

    fn set_look(&self, look: Look, cx: &mut Context<Self>) {
        self.with_windows(cx, move |windows, cx| windows.set_look(look, cx));
    }

    fn appearance_choice(cx: &Context<Self>) -> AnyElement {
        let look = Look::of(cx);
        let selected = APPEARANCES
            .iter()
            .position(|(appearance, _)| *appearance == look.appearance)
            .unwrap_or(0);
        div()
            .flex_none()
            .child(
                SegmentedPicker::new("appearance", APPEARANCES.map(|(_, name)| name), selected)
                    .control_size(ControlSize::Large)
                    .on_change(cx.listener(move |this, index: &usize, _, cx| {
                        let (appearance, _) = APPEARANCES[*index];
                        this.set_look(Look { appearance, ..look }, cx);
                    })),
            )
            .into_any_element()
    }

    /// A dot in every color, with a ring around the chosen one.
    fn accent_choice(cx: &Context<Self>) -> AnyElement {
        let look = Look::of(cx);
        div()
            .id("accent")
            .role(Role::RadioGroup)
            .aria_label("Accent color")
            .flex()
            .flex_none()
            .gap(px(4.))
            .children(Accent::ALL.map(|accent| {
                let is_chosen = accent == look.accent;
                let ring = if is_chosen { 0.85 } else { 0. };
                div()
                    .id(accent.name())
                    .role(Role::RadioButton)
                    .aria_label(accent.name())
                    .aria_toggled(if is_chosen {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .focusable()
                    .tab_stop(true)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(24.))
                    .rounded_full()
                    .border_2()
                    .border_color(theme::text().opacity(ring))
                    .when(!is_chosen, |dot| {
                        dot.hover(|dot| dot.border_color(theme::text().opacity(0.25)))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_look(Look { accent, ..look }, cx);
                    }))
                    .child(div().size(px(16.)).rounded_full().bg(accent.color()))
            }))
            .into_any_element()
    }

    /// Who the instance is played as.
    fn account_choice(&self, cx: &Context<Self>) -> AnyElement {
        let scope = Scope::Instance;
        let Screen::Instance(screen) = &self.screen else {
            return div().into_any_element();
        };
        let accounts: Vec<Choice> = screen.details.accounts.clone();
        let current = self.text(scope, "InstanceAccountId");
        let selected = if self.is_on(scope, "UseAccountForInstance") {
            accounts
                .iter()
                .position(|account| account.id == current)
                .map(|index| index + 1)
        } else {
            Some(0)
        };
        let names = std::iter::once("The default account".to_owned())
            .chain(accounts.iter().map(|account| account.name.clone()));
        PopUpPicker::new("account", "Play as", names, selected)
            .placeholder("An account that was removed")
            .control_size(ControlSize::Large)
            .on_change(cx.listener(move |this, index: &usize, _, cx| {
                if let Some(account) = index.checked_sub(1).map(|index| &accounts[index]) {
                    this.set(scope, "InstanceAccountId", json!(account.id), cx);
                }
                this.set(scope, "UseAccountForInstance", json!(*index > 0), cx);
            }))
            .into_any_element()
    }

    /// The world or server that opens when the game starts.
    fn quick_play(&self, cx: &Context<Self>) -> AnyElement {
        const ON: &str = "JoinServerOnLaunch";
        const SERVER: &str = "JoinServerOnLaunchAddress";
        const WORLD: &str = "JoinWorldOnLaunch";
        let scope = Scope::Instance;
        let Screen::Instance(screen) = &self.screen else {
            return div().into_any_element();
        };
        let mut worlds: Vec<_> = self
            .page("worlds")
            .rows
            .iter()
            .map(|world| world.file.clone())
            .collect();
        worlds.sort();
        let world = self.text(scope, WORLD);
        let has_worlds = screen.details.quick_play && !worlds.is_empty();
        let selected = match (self.is_on(scope, ON), world.is_empty()) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => 2,
        };
        let mut options = vec!["Nothing", "A server"];
        if has_worlds || selected == 2 {
            options.push("A world");
        }
        let first_world = worlds.first().cloned().unwrap_or_default();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                PopUpPicker::new("quick-play", "Open right away", options, Some(selected))
                    .control_size(ControlSize::Large)
                    .on_change(cx.listener(move |this, index: &usize, _, cx| {
                        let world = if *index == 2 {
                            first_world.as_str()
                        } else {
                            ""
                        };
                        this.set(scope, WORLD, json!(world), cx);
                        if *index != 1 {
                            this.set(scope, SERVER, json!(""), cx);
                        }
                        this.set(scope, ON, json!(*index > 0), cx);
                    })),
            )
            .when(selected == 1, |row| {
                row.child(div().w(px(170.)).child(self.text_field(
                    scope,
                    "Address of the server",
                    SERVER,
                    "Address".into(),
                    cx,
                )))
            })
            .when(selected == 2, |row| {
                let index = worlds.iter().position(|name| *name == world);
                row.child(
                    PopUpPicker::new("world", "World", worlds.clone(), index)
                        .placeholder(world)
                        .control_size(ControlSize::Large)
                        .on_change(cx.listener(move |this, index: &usize, _, cx| {
                            this.set(scope, WORLD, json!(worlds[*index]), cx);
                        })),
                )
            })
            .into_any_element()
    }

    /// A name and a value on each line, and an empty line for another.
    fn variables(
        &self,
        scope: Scope,
        key: &'static str,
        cx: &Context<Self>,
    ) -> havasu_ui::gpui::Div {
        let variables: Map<String, Value> =
            serde_json::from_str(&self.text(scope, key)).unwrap_or_default();
        let change = move |this: &mut Self,
                           cx: &mut Context<Self>,
                           edit: &dyn Fn(&mut Map<String, Value>)| {
            let mut variables: Map<String, Value> =
                serde_json::from_str(&this.text(scope, key)).unwrap_or_default();
            edit(&mut variables);
            this.set(scope, key, json!(Value::Object(variables).to_string()), cx);
        };
        let line = |name: String, value: Option<String>| {
            let old = name.clone();
            let id = format!("{}/{key}/{name}", self.scope_id(scope));
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div().w(px(170.)).flex_none().child(
                        TextField::new(
                            SharedString::from(format!("{id}/name")),
                            "Name",
                            name.clone(),
                        )
                        .placeholder("New variable")
                        .font_family(monospace())
                        .on_commit(cx.listener(
                            move |this, new: &SharedString, _, cx| {
                                let new = new.trim().to_owned();
                                change(this, cx, &|variables| {
                                    let value = variables.remove(&old).unwrap_or(json!(""));
                                    if !new.is_empty() {
                                        variables.insert(new.clone(), value);
                                    }
                                });
                            },
                        )),
                    ),
                )
                .when_some(value, |row, value| {
                    let (changed, removed) = (name.clone(), name.clone());
                    row.child(
                        div().flex_1().min_w_0().child(
                            TextField::new(
                                SharedString::from(format!("{id}/value")),
                                "Value",
                                value,
                            )
                            .placeholder("Value")
                            .font_family(monospace())
                            .on_commit(cx.listener(
                                move |this, value: &SharedString, _, cx| {
                                    change(this, cx, &|variables| {
                                        variables.insert(changed.clone(), json!(value));
                                    });
                                },
                            )),
                        ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id}/remove")))
                            .role(Role::Button)
                            .aria_label(format!("Remove {name}"))
                            .flex_none()
                            .rounded_full()
                            .hover(|button| button.bg(theme::text().opacity(0.1)))
                            .child(icon(icons::CLOSE, 22.).color(theme::text().opacity(0.6)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                change(this, cx, &|variables| {
                                    variables.remove(&removed);
                                });
                            })),
                    )
                })
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(14.))
            .children(variables.iter().map(|(name, value)| {
                let value = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);
                line(name.clone(), Some(value))
            }))
            .child(line(String::new(), None))
    }
}

/// A setting that is below its title.
fn stacked(setting: &'static Setting, control: impl IntoElement) -> havasu_ui::gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(7.))
        .px(px(14.))
        .py(px(11.))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .text_size(px(13.))
                .line_height(px(17.))
                .child(setting.title)
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme::secondary_text())
                        .child(setting.detail),
                ),
        )
        .child(control)
}

/// A font for commands and logs that every system has.
pub(crate) fn monospace() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(target_os = "windows") {
        "Consolas"
    } else {
        "monospace"
    }
}

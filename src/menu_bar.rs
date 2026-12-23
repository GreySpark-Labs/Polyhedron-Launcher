//! The menu bar, the menu in the Dock, and the keyboard. The items are the ones that Prism has in
//! its own menu bar, and its actions are what they trigger.

use crate::{
    backend::{Instance, MenuItem as Item, State},
    desktop,
    look::{APPEARANCES, Look},
};
use havasu_ui::{
    Appearance, edit,
    gpui::{Action, App, KeyBinding, Menu, MenuItem, SharedString, SystemMenuType, actions},
    shortcut,
};

actions!(
    polyhedron,
    [
        Quit,
        Hide,
        HideOthers,
        ShowAll,
        CloseWindow,
        Minimize,
        Zoom,
        ShowLibrary,
        ArrangeInFront,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
    ]
);

/// Triggers an action of Prism's main window, by its name there.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = polyhedron, no_json)]
pub struct Prism {
    pub name: SharedString,
}

/// Uses an account, by its place in the menu.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = polyhedron, no_json)]
pub struct ChooseAccount {
    pub index: usize,
}

/// Makes all windows light or dark.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = polyhedron, no_json)]
pub struct SetAppearance {
    pub appearance: Appearance,
}

/// Launches an instance, or shows its log if it is running.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = polyhedron, no_json)]
pub struct LaunchInstance {
    pub id: SharedString,
}

/// Opens a window about the selected instance, by the name of Prism's page.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = polyhedron, no_json)]
pub struct ShowPage {
    pub page: SharedString,
}

/// What an item does that can't be used now, which is nothing. Its shortcut still shows.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = polyhedron, no_json)]
pub struct Unavailable {
    pub name: SharedString,
}

/// Prism's shortcuts. Those that would get in the way of typing don't work in text fields.
const SHORTCUTS: [(&str, &str, Option<&str>); 13] = [
    (shortcut!("n"), "actionAddInstance", None),
    (shortcut!(","), "actionSettings", None),
    (shortcut!("o"), "actionLaunchInstance", None),
    ("enter", "actionLaunchInstance", Some("Library")),
    (shortcut!("k"), "actionKillInstance", None),
    (shortcut!("i"), "actionEditInstance", None),
    (shortcut!("g"), "actionChangeInstGroup", None),
    (shortcut!("d"), "actionCopyInstance", None),
    ("f2", "actionRenameInstance", Some("Library")),
    (
        shortcut!("backspace"),
        "actionDeleteInstance",
        Some("!TextField"),
    ),
    ("delete", "actionDeleteInstance", Some("Library")),
    ("backspace", "actionDeleteInstance", Some("Library")),
    (
        shortcut!("z"),
        "actionUndoTrashInstance",
        Some("!TextField"),
    ),
];

/// How many instances are among those that were played last.
const RECENT: usize = 10;

/// Binds the same keys as Prism, and those that every program has.
pub fn bind_keys(cx: &mut App) {
    edit::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new(shortcut!("q"), Quit, None),
        KeyBinding::new(shortcut!("w"), CloseWindow, None),
        KeyBinding::new(shortcut!("0"), ShowLibrary, None),
        KeyBinding::new("left", SelectLeft, Some("Library")),
        KeyBinding::new("right", SelectRight, Some("Library")),
        KeyBinding::new("up", SelectUp, Some("Library")),
        KeyBinding::new("down", SelectDown, Some("Library")),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-m", Minimize, None),
            KeyBinding::new("cmd-h", Hide, None),
            KeyBinding::new("alt-cmd-h", HideOthers, None),
        ]);
    }
    for (key, name, context) in SHORTCUTS {
        cx.bind_keys([
            KeyBinding::new(key, Prism { name: name.into() }, context),
            // Nothing has this context. It is only for the menu.
            KeyBinding::new(key, Unavailable { name: name.into() }, Some("Nowhere")),
        ]);
    }
    let numbers = [
        shortcut!("1"),
        shortcut!("2"),
        shortcut!("3"),
        shortcut!("4"),
        shortcut!("5"),
        shortcut!("6"),
        shortcut!("7"),
        shortcut!("8"),
        shortcut!("9"),
    ];
    cx.bind_keys(
        numbers
            .into_iter()
            .enumerate()
            .map(|(index, key)| KeyBinding::new(key, ChooseAccount { index }, None)),
    );
}

fn unavailable(title: impl Into<SharedString>, name: impl Into<SharedString>) -> MenuItem {
    MenuItem::action(title, Unavailable { name: name.into() }).disabled(true)
}

/// An item for one of Prism's actions.
fn prism(state: &State, title: &'static str, name: &'static str) -> MenuItem {
    if state.can(name) {
        MenuItem::action(title, Prism { name: name.into() })
    } else {
        unavailable(title, name)
    }
}

/// The items of one of Prism's menus.
fn items(items: &[Item]) -> Vec<MenuItem> {
    items
        .iter()
        .map(|item| match &item.title {
            None => MenuItem::separator(),
            Some(title) if !item.items.is_empty() => {
                MenuItem::submenu(Menu::new(title.clone()).items(self::items(&item.items)))
            }
            Some(title) if item.enabled => MenuItem::action(
                title.clone(),
                Prism {
                    name: item.id.clone().into(),
                },
            )
            .checked(item.checked),
            Some(title) => unavailable(title.clone(), item.id.clone()).checked(item.checked),
        })
        .collect()
}

fn appearances(look: Look) -> impl Iterator<Item = MenuItem> {
    APPEARANCES.into_iter().map(move |(appearance, title)| {
        MenuItem::action(title, SetAppearance { appearance }).checked(look.appearance == appearance)
    })
}

/// The accounts, which have shortcuts, and what is below them.
fn accounts(state: &State) -> Vec<MenuItem> {
    let all = state.menu("accounts");
    let count = state.account_items().len();
    all[..count]
        .iter()
        .enumerate()
        .map(|(index, item)| {
            MenuItem::action(
                item.title.clone().unwrap_or_default(),
                ChooseAccount { index },
            )
            .checked(item.checked)
        })
        .chain(items(&all[count..]))
        .collect()
}

/// The instances that were played last, the last one first.
fn recent(state: &State) -> Vec<&Instance> {
    let mut instances: Vec<_> = state
        .groups
        .iter()
        .flat_map(|group| &group.instances)
        .filter(|instance| instance.last_launch > 0)
        .collect();
    instances.sort_by_key(|instance| std::cmp::Reverse(instance.last_launch));
    instances.truncate(RECENT);
    instances
}

fn recent_items(state: &State) -> Vec<MenuItem> {
    let instances: Vec<_> = recent(state)
        .into_iter()
        .map(|instance| {
            MenuItem::action(
                instance.name.clone(),
                LaunchInstance {
                    id: instance.id.clone().into(),
                },
            )
            .checked(instance.running)
        })
        .collect();
    if instances.is_empty() {
        vec![unavailable("Nothing Played Yet", "")]
    } else {
        instances
    }
}

fn menus(state: &State, look: Look) -> Vec<Menu> {
    let has_instance = !state.selection.id.is_empty();
    let page = |title: &'static str, page: &'static str| {
        if has_instance {
            MenuItem::action(title, ShowPage { page: page.into() })
        } else {
            unavailable(title, page)
        }
    };
    let submenu = |title: &'static str, name: &str| {
        let items = if has_instance {
            items(state.menu(name))
        } else {
            Vec::new()
        };
        MenuItem::submenu(Menu::new(title).disabled(items.is_empty()).items(items))
    };
    // Its place is in the first menu.
    let help: Vec<_> = state
        .menu("help")
        .iter()
        .filter(|item| item.id != "actionAbout")
        .cloned()
        .collect();
    vec![
        Menu::new("Polyhedron Launcher").items([
            prism(state, "About Polyhedron Launcher", "actionAbout"),
            prism(state, "Check for Updates…", "actionCheckUpdate"),
            MenuItem::separator(),
            prism(state, "Settings…", "actionSettings"),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Polyhedron Launcher", Hide),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
            MenuItem::action("Quit Polyhedron Launcher", Quit),
        ]),
        Menu::new("File").items([
            prism(state, "Add Instance…", "actionAddInstance"),
            MenuItem::submenu(Menu::new("Launch Recent").items(recent_items(state))),
            MenuItem::separator(),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        Menu::new("Edit").items(edit::menu_items().into_iter().chain([
            MenuItem::separator(),
            prism(
                state,
                "Undo Last Instance Deletion",
                "actionUndoTrashInstance",
            ),
        ])),
        Menu::new("View").items(items(state.menu("view")).into_iter().chain([
            MenuItem::submenu(Menu::new("Appearance").items(appearances(look))),
            MenuItem::separator(),
        ])),
        Menu::new("Instance").items([
            prism(state, "Launch", "actionLaunchInstance"),
            submenu("Launch Options", "launch"),
            prism(state, "Stop", "actionKillInstance"),
            MenuItem::separator(),
            prism(state, "Edit…", "actionEditInstance"),
            page("Worlds & Servers", "worlds"),
            page("Screenshots", "screenshots"),
            prism(state, "Folder", "actionViewSelectedInstFolder"),
            MenuItem::separator(),
            prism(state, "Rename…", "actionRenameInstance"),
            prism(state, "Change Icon…", "actionChangeInstIcon"),
            prism(state, "Change Group…", "actionChangeInstGroup"),
            MenuItem::separator(),
            prism(state, "Duplicate…", "actionCopyInstance"),
            submenu("Export", "export"),
            prism(state, "Create Shortcut…", "actionCreateInstanceShortcut"),
            MenuItem::separator(),
            prism(state, "Delete…", "actionDeleteInstance"),
        ]),
        Menu::new("Folders").items(items(state.menu("folders"))),
        Menu::new("Accounts").items(accounts(state)),
        // The system adds the windows that are open.
        Menu::new("Window").items([
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
            MenuItem::separator(),
            MenuItem::action("Instances", ShowLibrary),
            MenuItem::separator(),
            MenuItem::action("Bring All to Front", ArrangeInFront),
        ]),
        // And here, it adds the search.
        Menu::new("Help").items(items(&help)),
    ]
}

/// Fills the menu bar, unless it already shows this. Returns what identifies its content.
pub fn update(state: &State, shown: &str, cx: &App) -> Option<String> {
    let look = Look::of(cx);
    let content = format!(
        "{:?} {:?} {:?} {} {look:?}",
        state.menus,
        state.actions,
        recent(state)
            .iter()
            .map(|instance| (&instance.id, &instance.name, instance.running))
            .collect::<Vec<_>>(),
        state.selection.id.is_empty(),
    );
    if content == shown {
        return None;
    }
    cx.set_menus(menus(state, look));
    desktop::set_help_menu("Help");
    let mut dock = recent_items(state);
    dock.extend([
        MenuItem::separator(),
        prism(state, "Add Instance…", "actionAddInstance"),
    ]);
    cx.set_dock_menu(dock);
    Some(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn state() -> State {
        serde_json::from_value(json!({
            "groups": [{ "name": "", "collapsed": false, "instances": [
                { "id": "old", "name": "Old", "last_launch": 1 },
                { "id": "never", "name": "Never" },
                { "id": "new", "name": "New", "last_launch": 2 },
            ] }],
            "selection": { "id": "old", "name": "Old" },
            "actions": { "actionLaunchInstance": true, "actionKillInstance": false },
            "menus": { "accounts": [
                { "id": "#1", "title": "Someone", "enabled": true, "checked": true },
                { "id": "#2", "title": "Someone else", "enabled": true },
                {},
                { "id": "actionManageAccounts", "title": "Manage Accounts…", "enabled": true },
            ] },
        }))
        .expect("the state should be valid")
    }

    #[test]
    fn puts_the_instance_that_was_played_last_first() {
        let state = state();
        let ids: Vec<_> = recent(&state).iter().map(|it| it.id.as_str()).collect();
        assert_eq!(ids, ["new", "old"]);
    }

    #[test]
    fn only_accounts_are_chosen_by_their_place() {
        let is_choice = |item: &MenuItem| matches!(item, MenuItem::Action { action, .. } if action.partial_eq(&ChooseAccount { index: 1 }));
        let items = accounts(&state());
        assert_eq!(items.len(), 4);
        assert!(is_choice(&items[1]) && items[0].is_checked());
        assert!(!items[3..].iter().any(is_choice));
    }

    #[test]
    fn what_prism_does_not_allow_is_disabled() {
        let state = state();
        assert!(!prism(&state, "Launch", "actionLaunchInstance").is_disabled());
        assert!(prism(&state, "Stop", "actionKillInstance").is_disabled());
    }
}

//! Renders the window offscreen, with made-up instances. The image ends up in `target/snapshots`.
//!
//! `POLYHEDRON_SNAPSHOT_STATE` can name a file with a state that Prism sent, to render that instead.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use havasu_ui::{
    Appearance,
    gpui::{
        AnyWindowHandle, AppContext, InputEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
        WindowAppearance, point, px, size,
    },
};
use polyhedron_launcher::{
    Kind, Launcher, MenuPlace,
    backend::{
        Backend, Catalog, InstanceDetails, LogUpdate, Page, Preferences, Project, Prompt, State,
    },
    look::{Accent, Look},
    menu_bar,
};
use serde_json::json;

fn state() -> State {
    if let Some(path) = std::env::var_os("POLYHEDRON_SNAPSHOT_STATE") {
        let state = std::fs::read_to_string(path).expect("the state should be readable");
        return serde_json::from_str(&state).expect("the state should be valid");
    }
    let icon = |name: &str| {
        let path = format!(
            "{}/backend/PrismLauncher/launcher/resources/multimc/scalable/instances/{name}.svg",
            env!("CARGO_MANIFEST_DIR")
        );
        json!({ "path": path, "has_margin": true })
    };
    let instances = |instances: &[(&str, &str)]| -> Vec<_> {
        instances
            .iter()
            .map(|(name, key)| json!({ "id": name, "name": name, "icon": icon(key) }))
            .collect()
    };
    let actions = [
        "actionSettings",
        "actionCheckUpdate",
        "actionCAT",
        "actionLaunchInstance",
        "actionEditInstance",
        "actionViewSelectedInstFolder",
        "actionExportInstance",
        "actionCopyInstance",
        "actionCreateInstanceShortcut",
        "actionDeleteInstance",
    ];
    serde_json::from_value(json!({
        "groups": [
            { "name": "", "collapsed": false, "instances": instances(&[
                ("Vanilla 26.4", "grass"), ("26.4.1-rc-1", "dirt"), ("Fabric 26.3", "diamond"),
                ("Quilt 1.18.2", "gold"), ("NeoForge 1.21.1", "iron"), ("Forge 1.12.2", "tnt"),
            ]) },
            { "name": "Modpacks", "collapsed": false, "instances": instances(&[
                ("Cobblemon", "bee"), ("Better MC", "enderman"), ("Create+", "flame"),
                ("Avenue", "brick"), ("RLCraft", "creeper"), ("Better Than Adventure!", "fox"),
            ]) },
            { "name": "Vanilla-like", "collapsed": false, "instances": instances(&[
                ("Fabulously Optimized", "chicken"),
            ]) },
        ],
        "selection": {
            "id": "Avenue", "name": "Avenue", "icon": icon("brick"), "version": "Minecraft 1.20.1",
            "details": ["Last played: 9/12/26 20:54", "for 12min 2s", "Total played: 12min 41s"],
        },
        "account": { "name": "kdcMC" },
        "actions": actions.map(|name| (name, true)).into_iter().collect::<std::collections::HashMap<_, _>>(),
        "total_playtime": "Total playtime: 16h 39min",
    }))
    .expect("the state should be valid")
}

fn render(
    name: &str,
    change: impl Fn(&mut Launcher, &mut havasu_ui::gpui::Context<Launcher>) + 'static,
) -> image::RgbaImage {
    render_in(name, 840., 640., change)
}

fn render_in(
    name: &str,
    width: f32,
    height: f32,
    change: impl Fn(&mut Launcher, &mut havasu_ui::gpui::Context<Launcher>) + 'static,
) -> image::RgbaImage {
    let mut cx = havasu_ui::headless();
    cx.update(|cx| {
        Look::default().apply(cx);
        menu_bar::bind_keys(cx);
    });
    let handle: AnyWindowHandle = cx
        .open_window(size(px(width), px(height)), move |window, cx| {
            let launcher = cx.new(|cx| {
                let mut launcher = Launcher::new(Backend::disconnected(), cx);
                launcher.set_state(state(), cx);
                change(&mut launcher, cx);
                launcher
            });
            cx.new(|cx| Kind::Library.window().frame(launcher, window, cx))
        })
        .expect("the window should open")
        .into();
    cx.simulate_window_appearance_change(handle, WindowAppearance::Dark);
    cx.update_window(handle, |_, window, _| window.activate_window())
        .expect("the window should be open");
    // Pictures load in the background.
    for _ in 0..20 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
        cx.update_window(handle, |_, window, _| window.refresh())
            .expect("the window should be open");
    }
    cx.run_until_parked();
    let image = cx.capture_screenshot(handle).expect("it should render");
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/target/snapshots");
    std::fs::create_dir_all(directory).expect("the directory should be writable");
    image
        .save(format!("{directory}/{name}.png"))
        .expect("the image should be writable");

    // The same window has to become light, in another color, while it is open.
    cx.update(|cx| {
        let look = Look {
            appearance: Appearance::Light,
            accent: Accent::Blue,
        };
        look.set(cx);
    });
    for _ in 0..2 {
        cx.update_window(handle, |_, window, _| window.refresh())
            .expect("the window should be open");
        cx.run_until_parked();
    }
    let light = cx.capture_screenshot(handle).expect("it should render");
    light
        .save(format!("{directory}/light-{name}.png"))
        .expect("the image should be writable");
    let brightness = |image: &image::RgbaImage| {
        let pixels = image.pixels().step_by(97);
        pixels.map(|pixel| u64::from(pixel.0[1])).sum::<u64>()
    };
    assert!(brightness(&light) > brightness(&image) * 2, "{name}");
    image
}

fn render_library(
    name: &str,
    change: impl Fn(&mut Launcher, &mut havasu_ui::gpui::Context<Launcher>) + 'static,
) {
    let image = render(name, change);

    // The library hides the desktop, and the sidebar doesn't.
    let pixel =
        |x: u32, y: u32| *image.get_pixel(x * image.width() / 840, y * image.height() / 640);
    assert_eq!(pixel(400, 500).0, [0x22, 0x22, 0x22, 0xff]);
    // The selection and the play button are filled with the accent color.
    let [red, green, blue, _] = pixel(717, 234).0;
    assert!(
        green > 200 && red < green && blue < red,
        "{red} {green} {blue}"
    );
}

#[test]
fn renders_the_window() {
    render_library("window", |_, _| {});
}

#[test]
fn renders_a_menu() {
    render_library("menu", |launcher, cx| {
        let mut state = state();
        let items = json!([
            { "id": "#1", "title": "kdcMC", "enabled": true, "checked": true },
            { "id": "#2", "title": "Someone else", "enabled": true },
            {},
            { "id": "actionNoDefaultAccount", "title": "No Default Account" },
            { "id": "actionManageAccounts", "title": "Manage Accounts…", "enabled": true },
        ]);
        state.menus.insert("accounts".to_owned(), from_json(items));
        launcher.set_state(state, cx);
        launcher.open_menu("accounts", MenuPlace::Above("accounts"), cx);
    });
}

/// The play button turns into one that stops the game.
#[test]
fn renders_a_running_instance() {
    let image = render("running", |launcher, cx| {
        let mut state = state();
        state.selection.running = true;
        state.actions.insert("actionKillInstance".to_owned(), true);
        launcher.set_state(state, cx);
    });
    let [red, green, blue, _] = image
        .get_pixel(717 * image.width() / 840, 234 * image.height() / 640)
        .0;
    assert!(
        red > 200 && green < 160 && blue < 170,
        "{red} {green} {blue}"
    );
}

fn preferences() -> Preferences {
    serde_json::from_value(json!({
        "values": {
            "InstSortMode": "Name", "InstRenamingMode": "AskEverytime", "RecordGameTime": true,
            "ShowGameTime": true, "ShowGlobalGameTime": true, "ShowGameTimeWithoutDays": false,
            "CheckForUpdates": true, "UpdateIntervalHours": 24,
            "MaxMemAlloc": 6144, "MinMemAlloc": 512, "PermGen": 128, "LowMemWarning": true,
            "AutomaticJavaSwitch": true, "AutomaticJavaDownload": true, "IgnoreJavaWizard": false,
            "JavaPath": "", "IgnoreJavaCompatibility": false, "JvmArgs": "",
            "ProxyType": "Default", "ProxyAddr": "127.0.0.1", "ProxyPort": 8080, "ProxyUser": "",
            "ProxyPass": "", "PastebinType": 3, "PastebinCustomAPIBase": "",
            "TheCat": true, "BackgroundCat": "kitteh", "CatOpacity": 80,
        },
        "choices": {
            "memory": 24576,
            "cats": [{ "id": "kitteh", "name": "Background Cat" }],
            "paste_services": [{ "id": "3", "name": "mclo.gs", "address": "https://api.mclo.gs" }],
        },
    }))
    .expect("the settings should be valid")
}

fn details() -> InstanceDetails {
    let state = state();
    let mut details: InstanceDetails = serde_json::from_value(json!({
        "id": "Avenue", "name": "Avenue", "version": "1.20.1", "loaders": ["Fabric Loader 0.18.4"],
        "last_played": "9/12/26 20:54", "last_duration": "12min 2s", "total_duration": "12min 41s",
        "notes": "Seed of the first world: 8675309",
        "pages": ["mods", "resourcepacks", "shaderpacks", "version", "worlds", "servers"],
        "values": {
            "OverrideMemory": true, "MaxMemAlloc": 8192, "MinMemAlloc": 512, "PermGen": 128,
            "LowMemWarning": true, "OverrideJavaLocation": false, "JavaPath": "",
            "IgnoreJavaCompatibility": false, "OverrideJavaArgs": false, "JvmArgs": "",
            "OverrideWindow": true, "LaunchMaximized": false, "MinecraftWinWidth": 854,
            "MinecraftWinHeight": 480, "CloseAfterLaunch": false, "QuitAfterGameStop": false,
            "OverrideConsole": false, "ShowConsole": false, "ShowConsoleOnError": true,
            "AutoCloseConsole": false,
        },
    }))
    .expect("the instance should be valid");
    details.icon = state.selection.icon;
    details
}

fn mods() -> Page {
    let row = |name: &str, version: &str, description: &str, enabled: bool| {
        json!({
            "key": name, "name": name, "version": version, "description": description,
            "enabled": enabled, "provider": "Modrinth", "file": format!("{name}.jar"),
        })
    };
    let action = |enabled| json!({ "title": "", "enabled": enabled });
    serde_json::from_value(json!({
        "title": "Mods",
        "rows": [
            row("Fabric API", "0.92.2", "Hooks that most other mods are built on", true),
            row("Iris", "1.7.2", "Shaders that work together with Sodium", false),
            row("Lithium", "0.11.2", "Makes the game's logic faster", true),
            row("Mod Menu", "7.2.2", "A list of mods inside the game, which is long enough to be cut off", true),
            row("Sodium", "0.5.11", "A faster renderer", true),
        ],
        "selection": ["Lithium"],
        "actions": {
            "actionAddItem": action(true), "actionDownloadItem": action(true),
            "actionUpdateItem": action(true), "actionChangeVersion": action(true),
            "actionViewHomepage": action(false), "actionRemoveItem": action(true),
        },
    }))
    .expect("the list should be valid")
}

/// The list on the left lets the desktop through, and the section that is shown is highlighted.
fn check_page(image: &image::RgbaImage) {
    let (width, height) = image.dimensions();
    let pixel = |x: u32, y: u32| *image.get_pixel(x * width / 840, y * height / 640);
    assert_ne!(pixel(100, 560).0, [0x22, 0x22, 0x22, 0xff]);
    assert_eq!(pixel(208, 400).0, [0x22, 0x22, 0x22, 0xff]);
    let is_highlighted = |y| {
        let [red, green, blue, _] = pixel(180, y).0;
        green > 180 && red < green && blue < red
    };
    assert!((60..560).any(is_highlighted));
}

#[test]
fn renders_the_settings() {
    for (name, section) in [("settings", ""), ("settings-java", "java-settings")] {
        check_page(&render(name, move |launcher, cx| {
            launcher.show_settings(section, cx);
            launcher.set_preferences(preferences(), cx);
        }));
    }
}

#[test]
fn renders_the_pages_of_an_instance() {
    for (name, section) in [("overview", ""), ("mods", "mods")] {
        check_page(&render(name, move |launcher, cx| {
            launcher.show_instance("Avenue", section, cx);
            launcher.set_preferences(preferences(), cx);
            launcher.set_instance(details(), cx);
            launcher.set_page("mods".to_owned(), mods(), cx);
        }));
    }
}

#[test]
fn renders_a_log() {
    check_page(&render("log", |launcher, cx| {
        launcher.show_instance("Avenue", "console", cx);
        launcher.set_instance(details(), cx);
        let lines = [
            (6, "[main/INFO]: Loading"),
            (8, "[main/WARN]: Slow"),
            (9, "[main/ERROR]: Oh no"),
        ];
        launcher.add_log(
            LogUpdate {
                reset: true,
                lines: lines.map(|(level, text)| (level, text.to_owned())).into(),
                ..LogUpdate::default()
            },
            cx,
        );
    }));
}

#[test]
fn renders_the_settings_of_an_instance() {
    check_page(&render("instance-settings", |launcher, cx| {
        launcher.show_instance("Avenue", "settings", cx);
        launcher.set_preferences(preferences(), cx);
        launcher.set_instance(details(), cx);
    }));
}

#[test]
fn renders_the_worlds() {
    check_page(&render("worlds", |launcher, cx| {
        launcher.show_instance("Avenue", "worlds", cx);
        launcher.set_instance(details(), cx);
    }));
}

#[test]
fn renders_the_screenshots() {
    let screenshots = |launcher: &mut Launcher, cx: &mut havasu_ui::gpui::Context<Launcher>| {
        launcher.show_instance("Avenue", "screenshots", cx);
        launcher.set_instance(details(), cx);
        let rows: Vec<_> = (0..7)
            .map(|index| json!({ "key": format!("{index}"), "name": format!("2026-09-1{index}") }))
            .collect();
        let page = from_json(json!({ "title": "Screenshots", "rows": rows }));
        launcher.set_page("screenshots".to_owned(), page, cx);
    };
    let image = render("screenshots", screenshots);
    // There is no list on the left.
    assert_eq!(
        image.get_pixel(20, image.height() - 40).0,
        [0x22, 0x22, 0x22, 0xff]
    );
    render_in("small-screenshots", 660., 560., screenshots);
}

#[test]
fn fits_into_the_smallest_window() {
    for section in [
        "java-settings",
        "appearance-settings",
        "apis",
        "external-tools",
    ] {
        render_in(
            &format!("small-{section}"),
            660.,
            560.,
            move |launcher, cx| {
                launcher.show_settings(section, cx);
                launcher.set_preferences(preferences(), cx);
            },
        );
    }
    render_in("small-overview", 660., 560., |launcher, cx| {
        launcher.show_instance("Avenue", "", cx);
        launcher.set_preferences(preferences(), cx);
        launcher.set_instance(details(), cx);
        launcher.set_page("mods".to_owned(), mods(), cx);
    });
    render_in("small-mods", 660., 560., |launcher, cx| {
        launcher.show_instance("Avenue", "mods", cx);
        launcher.set_preferences(preferences(), cx);
        launcher.set_instance(details(), cx);
        launcher.set_page("mods".to_owned(), mods(), cx);
    });
}

fn from_json<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> T {
    serde_json::from_value(value).expect("it should be valid")
}

fn downloads() -> Catalog {
    let rows: Vec<_> = [
        ("Fabric API", true, false),
        ("Sodium", false, true),
        ("Iris Shaders", false, false),
        ("Mod Menu", false, true),
        ("Lithium", false, false),
        (
            "A mod with a name that is far too long to fit into one line of the list",
            true,
            false,
        ),
        ("Xaero's Minimap", false, false),
    ]
    .iter()
    .map(|(name, installed, chosen)| {
        json!({
            "name": name, "installed": installed, "chosen": chosen, "icon": "",
            "description": "Displays a map of the nearby world terrain, players, mobs and \
                            entities in the corner of your screen, and lets you create waypoints.",
        })
    })
    .collect();
    from_json(json!({
        "title": "Download mods", "kind": "mods", "page": "modrinth",
        "pages": [{ "id": "modrinth", "name": "Modrinth", "icon": "" }],
        "accept": "Review and confirm", "can_accept": true,
        "list": { "serial": 1, "rows": rows, "current": -1, "query": "", "more": true },
        "sorts": ["Sort by Relevance", "Sort by Downloads"], "sort": 0,
        "filters": [
            { "title": "Categories", "options": [{ "index": 0, "title": "Food", "on": true }] },
            { "title": "Loaders", "options": [
                { "index": 1, "title": "NeoForge", "on": false },
                { "index": 2, "title": "Fabric", "on": true },
            ] },
            { "title": "", "options": [{ "index": 3, "title": "Hide installed items", "on": false }] },
        ],
        "game_versions": ["1.21.1", "1.20.1"], "game_version": "1.21.1",
        "chosen": ["Sodium", "Mod Menu"],
    }))
}

fn project() -> Project {
    from_json(json!({
        "open": true, "name": "Sodium", "icon": "", "version": 0, "can_choose": true,
        "versions": ["Sodium 0.6.13 for Fabric 1.21.1 [release]"],
        "text": [
            { "kind": "text", "runs": [
                { "text": "Sodium", "link": "https://example.com" }, { "text": "\nby " },
                { "text": "someone", "link": "https://example.com" },
                { "text": "\n\nExternal links:\n- Issues: " },
                { "text": "https://example.com/issues", "link": "https://example.com/issues" },
            ] },
            { "kind": "rule" },
            { "kind": "heading", "level": 1, "runs": [{ "text": "A faster renderer" }] },
            { "kind": "text", "runs": [
                { "text": "Improves " }, { "text": "frame rates", "bold": true },
                { "text": " and " }, { "text": "stutter", "italic": true },
                { "text": ", see " }, { "text": "the wiki", "link": "https://example.com/wiki" },
                { "text": " for a description that is long enough to need a second line." },
            ] },
            { "kind": "item", "level": 1, "marker": "•", "runs": [{ "text": "The first point" }] },
            { "kind": "item", "level": 2, "marker": "•", "runs": [{ "text": "A detail of it" }] },
            { "kind": "code", "runs": [{ "text": "sodium.mixins=true", "code": true }] },
        ],
    }))
}

fn creation(page: &str) -> Catalog {
    let kinds = ["Releases", "Snapshots", "Betas", "Alphas", "Experiments"]
        .map(|kind| json!({ "id": kind, "title": kind, "on": kind == "Releases" }));
    let loaders = ["None", "NeoForge", "Forge", "Fabric", "Quilt", "LiteLoader"]
        .map(|loader| json!({ "id": loader, "title": loader, "on": loader == "Fabric" }));
    let versions = [
        "26.4.1", "26.4", "26.3", "26.2", "26.1", "1.21.11", "1.21.10", "1.21.9",
    ]
    .map(|id| json!({ "id": id, "kind": "release", "recommended": id == "26.4.1" }));
    let game = json!({
        "kinds": kinds, "loaders": loaders,
        "minecraft": { "versions": versions, "selected": 1, "loading": false },
        "loader": {
            "versions": [{ "id": "0.20.1", "kind": "", "recommended": true }],
            "selected": 0, "loading": false,
        },
    });
    let sources = [
        ("vanilla", "Custom"),
        ("import", "Import"),
        ("modrinth", "Modrinth"),
        ("technic", "Technic"),
    ]
    .map(|(id, name)| json!({ "id": id, "name": name, "icon": "" }));
    from_json(json!({
        "title": "New Instance", "page": page, "pages": sources, "accept": "OK", "can_accept": true,
        "creation": {
            "name": "", "suggestion": "26.4", "group": "Modpacks", "groups": ["Modpacks"],
            "icon": "", "path": "", "is_import": page == "import",
            "game": (page == "vanilla").then_some(game),
        },
    }))
}

fn review() -> Prompt {
    from_json(json!({
        "id": 1, "review": true, "title": "Confirm mods selection",
        "status": "You're about to download the following mods:",
        "items": (0..12).map(|index| json!({
            "name": format!("Mod {index}"), "note": "", "checked": index != 1, "changes": [],
            "details": ["Filename: mod-1.0.jar", "Provider: modrinth", "Version Type: release"],
        })).collect::<Vec<_>>(),
    }))
}

fn choice(is_loader: bool) -> Prompt {
    let kinds = [
        ("net.neoforged", "NeoForge"),
        ("net.minecraftforge", "Forge"),
        ("net.fabricmc.fabric-loader", "Fabric"),
        ("org.quiltmc.quilt-loader", "Quilt"),
        ("com.mumfrey.liteloader", "LiteLoader"),
    ]
    .map(|(id, title)| json!({ "id": id, "title": title, "on": title == "Fabric", "icon": "" }));
    let versions: Vec<_> = (0..20)
        .map(|index| {
            json!({ "id": format!("0.18.{}", 20 - index), "kind": "", "recommended": index == 0 })
        })
        .collect();
    from_json(json!({
        "id": 3, "choice": true, "title": "Change Minecraft version", "can_accept": true,
        "kinds": if is_loader { json!(kinds) } else { json!([]) },
        "versions": { "versions": versions, "selected": 0, "loading": false },
    }))
}

#[test]
fn renders_the_downloads() {
    check_page(&render("downloads", |launcher, cx| {
        launcher.set_catalog(downloads(), cx);
    }));
    check_page(&render("project", |launcher, cx| {
        launcher.set_catalog(downloads(), cx);
        launcher.set_project(project(), cx);
    }));
    render_in("small-downloads", 660., 560., |launcher, cx| {
        launcher.set_catalog(downloads(), cx);
    });
}

#[test]
fn renders_the_creation_of_an_instance() {
    for page in ["vanilla", "import"] {
        check_page(&render(&format!("new-{page}"), move |launcher, cx| {
            launcher.set_catalog(creation(page), cx);
        }));
    }
    render_in("small-new-vanilla", 660., 560., |launcher, cx| {
        launcher.set_catalog(creation("vanilla"), cx);
    });
}

#[test]
fn renders_what_prism_asks() {
    render("review", |launcher, cx| {
        launcher.set_catalog(downloads(), cx);
        launcher.set_prompt(review(), cx);
    });
    for (name, loader) in [("loaders", true), ("versions", false)] {
        render(name, move |launcher, cx| {
            launcher.set_prompt(choice(loader), cx);
        });
    }
    render_in("small-loaders", 660., 560., |launcher, cx| {
        launcher.set_prompt(choice(true), cx);
    });
    render("progress", |launcher, cx| {
        let prompt = json!({
            "id": 2, "title": "Please wait…", "status": "Downloading mods", "details": "3 of 8",
            "progress": 0.4, "abort": "Abort", "can_abort": true,
        });
        launcher.set_prompt(from_json(prompt), cx);
    });
}

/// Every other dialog of Prism comes as a sheet, made of these elements.
#[test]
fn renders_sheets() {
    let blocks = |text: &str| json!([{ "kind": "text", "runs": [{ "text": text }] }]);
    let alert = json!({
        "id": 3, "title": "Delete instance?",
        "sheet": {
            "title": "Delete instance?", "size": "alert", "symbol": "warning", "seq": 0,
            "elements": [{ "kind": "text", "tone": "", "blocks": blocks("This can't be undone.") }],
            "buttons": [
                { "id": "no", "title": "No", "role": "cancel", "enabled": true },
                { "id": "yes", "title": "Yes", "role": "destructive", "enabled": true },
            ],
        },
    });
    let form = json!({
        "id": 4, "title": "Export",
        "sheet": {
            "title": "Export", "size": "wide", "symbol": "", "seq": 0,
            "elements": [
                { "kind": "card", "title": "", "elements": [
                    { "kind": "field", "id": "name", "title": "Name", "value": "Avenue", "enabled": true },
                    { "kind": "field", "id": "summary", "title": "Summary", "value": "", "multiline": true, "enabled": true },
                    { "kind": "toggle", "id": "optional", "title": "Mark disabled files as optional", "on": true, "enabled": true },
                ] },
                { "kind": "list", "id": "files", "enabled": true, "rows": [
                    { "key": "0", "title": "config", "folder": true, "open": true, "check": 1, "enabled": true },
                    { "key": "0/0", "title": "sodium.json", "detail": "2 KiB", "depth": 1, "check": 2, "enabled": true },
                    { "key": "1", "title": "saves", "folder": true, "check": 0, "enabled": true },
                ] },
            ],
            "buttons": [
                { "id": "cancel", "title": "Cancel", "role": "cancel", "enabled": true },
                { "id": "ok", "title": "Export…", "role": "default", "enabled": true },
            ],
        },
    });
    for (name, prompt) in [("sheet-alert", alert), ("sheet-form", form)] {
        render(name, move |launcher, cx| {
            launcher.set_prompt(from_json(prompt.clone()), cx);
        });
    }
}

/// Opens a window, and moves the pointer over it from one point to others.
fn point_at(
    name: &str,
    change: impl Fn(&mut Launcher, &mut havasu_ui::gpui::Context<Launcher>) + 'static,
    is_pressed: bool,
    points: &[(f32, f32)],
) -> image::RgbaImage {
    let mut cx = havasu_ui::headless();
    cx.update(|cx| Look::default().apply(cx));
    let handle: AnyWindowHandle = cx
        .open_window(size(px(840.), px(640.)), move |window, cx| {
            let launcher = cx.new(|cx| {
                let mut launcher = Launcher::new(Backend::disconnected(), cx);
                launcher.set_state(state(), cx);
                change(&mut launcher, cx);
                launcher
            });
            cx.new(|cx| Kind::Library.window().frame(launcher, window, cx))
        })
        .expect("the window should open")
        .into();
    cx.simulate_window_appearance_change(handle, WindowAppearance::Dark);
    let button = is_pressed.then_some(MouseButton::Left);
    for (index, (x, y)) in points.iter().enumerate() {
        let position = point(px(*x), px(*y));
        cx.update_window(handle, |_, window, cx| {
            window.activate_window();
            let moved = MouseMoveEvent {
                position,
                pressed_button: button.filter(|_| index > 0),
                ..Default::default()
            };
            window.dispatch_event(moved.to_platform_input(), cx);
            if is_pressed && index == 0 {
                let pressed = MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    click_count: 1,
                    ..Default::default()
                };
                window.dispatch_event(pressed.to_platform_input(), cx);
            }
        })
        .expect("the window should be open");
        for _ in 0..60 {
            cx.advance_clock(std::time::Duration::from_millis(8));
            cx.update_window(handle, |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            })
            .expect("the window should be open");
            cx.run_until_parked();
        }
    }
    let image = cx.capture_screenshot(handle).expect("it should render");
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/target/snapshots");
    std::fs::create_dir_all(directory).expect("the directory should be writable");
    image
        .save(format!("{directory}/{name}.png"))
        .expect("the image should be writable");
    image
}

fn green(image: &image::RgbaImage, x: f32, y: f32) -> u8 {
    let scale = image.width() as f32 / 840.;
    image.get_pixel((x * scale) as u32, (y * scale) as u32).0[1]
}

/// The button for the other ways to launch covers the play button, also while that is dragged.
#[test]
fn launch_options_stay_on_top() {
    let at_rest = point_at("play-rest", |_, _| {}, true, &[(500., 560.)]);
    let dragged = point_at(
        "play-dragged",
        |_, _| {},
        true,
        &[(735., 225.), (840., 330.)],
    );
    for (x, y) in [(758., 256.), (772., 256.), (765., 248.)] {
        assert!(green(&at_rest, x, y) < 120 && green(&dragged, x, y) < 120);
    }
}

#[test]
fn the_icon_of_an_instance_responds_to_the_pointer() {
    let overview = |launcher: &mut Launcher, cx: &mut havasu_ui::gpui::Context<Launcher>| {
        launcher.show_instance("Avenue", "", cx);
        launcher.set_instance(details(), cx);
    };
    let away = point_at("icon-away", overview, false, &[(600., 600.)]);
    let on_icon = point_at(
        "icon-hovered",
        overview,
        false,
        &[(600., 600.), (265., 100.)],
    );
    let on_badge = point_at("icon-badge", overview, false, &[(600., 600.), (301., 146.)]);
    let sum = |image: &image::RgbaImage, x: f32, y: f32| {
        (0..12)
            .map(|step| u32::from(green(image, x + step as f32, y)))
            .sum::<u32>()
    };
    assert!(sum(&on_icon, 260., 100.) > sum(&away, 260., 100.));
    assert!(sum(&on_badge, 296., 139.) > sum(&away, 296., 139.));
}

/// Renders sheets as Prism described them, from the folder of JSON files that this variable names.
#[test]
fn renders_recorded_sheets() {
    let Some(folder) = std::env::var_os("POLYHEDRON_SNAPSHOT_SHEETS") else {
        return;
    };
    for entry in std::fs::read_dir(folder).expect("the folder should be readable") {
        let path = entry.expect("the file should be readable").path();
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let prompt = std::fs::read_to_string(&path).expect("the sheet should be readable");
        let prompt: serde_json::Value =
            serde_json::from_str(&prompt).expect("the sheet should be valid");
        render(&format!("sheet-{name}"), move |launcher, cx| {
            launcher.set_prompt(from_json(prompt.clone()), cx);
        });
    }
}

/// The bottom of the main button, in points, or 0 if there is none.
fn main_button_bottom(image: &image::RgbaImage) -> f32 {
    let scale = image.width() as f32 / 840.;
    let x = (650. * scale) as u32;
    let is_accent = |y: &u32| {
        let [red, green, blue, _] = image.get_pixel(x, *y).0.map(u32::from);
        green > 180 && green > red + 30 && green > blue + 60
    };
    let bottom = (image.height() / 2..image.height()).rev().find(is_accent);
    bottom.unwrap_or(0) as f32 / scale
}

/// A sheet doesn't jump to another height when its content is replaced.
#[test]
fn sheets_expand_and_shrink() {
    let sheet = |element: serde_json::Value| -> Prompt {
        from_json(json!({
            "id": 5, "title": "About",
            "sheet": {
                "title": "About", "size": "wide", "symbol": "", "seq": 0,
                "elements": [element],
                "buttons": [{ "id": "ok", "title": "Done", "role": "default", "enabled": true }],
            },
        }))
    };
    let blocks = json!([{ "kind": "text", "runs": [{ "text": "Some text" }] }]);
    let short = json!({ "kind": "text", "tone": "", "blocks": blocks });
    let long = json!({ "kind": "document", "blocks": blocks });

    let mut cx = havasu_ui::headless();
    cx.update(|cx| Look::default().apply(cx));
    let opened = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = opened.clone();
    let first = sheet(short.clone());
    let handle: AnyWindowHandle = cx
        .open_window(size(px(840.), px(640.)), move |window, cx| {
            let launcher = cx.new(|cx| {
                let mut launcher = Launcher::new(Backend::disconnected(), cx);
                launcher.set_state(state(), cx);
                launcher.set_prompt(first, cx);
                launcher
            });
            *slot.borrow_mut() = Some(launcher.clone());
            cx.new(|cx| Kind::Library.window().frame(launcher, window, cx))
        })
        .expect("the window should open")
        .into();
    cx.simulate_window_appearance_change(handle, WindowAppearance::Dark);
    let launcher = opened.borrow().clone().expect("there should be a launcher");
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/target/snapshots");
    std::fs::create_dir_all(directory).expect("the directory should be writable");
    // Draws the sheet right away, after some milliseconds, and once it has come to rest.
    let mut bottoms = |name: &str, element: Option<serde_json::Value>| {
        if let Some(element) = element {
            let prompt = sheet(element);
            cx.update(|cx| launcher.update(cx, |launcher, cx| launcher.set_prompt(prompt, cx)));
        }
        [0, 70, 400].map(|wait| {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            for _ in 0..2 {
                cx.update_window(handle, |_, window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                })
                .expect("the window should be open");
            }
            let image = cx.capture_screenshot(handle).expect("it should render");
            image
                .save(format!("{directory}/{name}-{wait}.png"))
                .expect("the image should be writable");
            main_button_bottom(&image)
        })
    };
    let [_, _, small] = bottoms("resize-before", None);
    let [start, middle, large] = bottoms("resize-expand", Some(long));
    assert!(small > 0. && large > small + 100., "{small} {large}");
    assert!(start < middle && middle < large, "{start} {middle} {large}");
    let [start, middle, end] = bottoms("resize-shrink", Some(short));
    assert!(start > middle && middle > end, "{start} {middle} {end}");
    assert!((end - small).abs() < 1., "{end} {small}");
}

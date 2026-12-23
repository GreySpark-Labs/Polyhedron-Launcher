//! Talks to Prism Launcher, which runs as another process and does everything but the main window.
//!
//! See `backend/PrismLauncher/launcher/polyhedron/Bridge.cpp` for the other end.

use anyhow::{Context as _, Result};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{ChildStdin, Command, Stdio},
    rc::Rc,
    sync::Arc,
};

/// Everything the main window shows.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct State {
    pub groups: Vec<Group>,
    pub selection: Selection,
    pub account: Account,
    /// Which of the actions of Prism's main window can be used right now.
    pub actions: BTreeMap<String, bool>,
    /// Prism's menus. An item without a title separates the others.
    pub menus: BTreeMap<String, Vec<MenuItem>>,
    /// The picture of the cat, if it should be shown.
    pub cat: String,
    pub cat_opacity: f32,
    pub total_playtime: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Group {
    /// Empty for instances that are in no group.
    pub name: String,
    pub collapsed: bool,
    pub instances: Vec<Instance>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub running: bool,
    pub broken: bool,
    /// When it was launched last, in milliseconds since 1970.
    pub last_launch: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Icon {
    pub path: String,
    /// Whether a twelfth of the picture is empty on each side.
    pub has_margin: bool,
}

/// The selected instance. Its id is empty if there is none.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Selection {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub version: String,
    pub details: Vec<String>,
    pub running: bool,
}

/// The account in use. Its name is empty if there is none.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Account {
    pub name: String,
    pub portrait: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MenuItem {
    /// What the action is called in Prism.
    #[serde(default)]
    pub id: String,
    pub title: Option<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub checked: bool,
    /// The menu that opens from this item.
    #[serde(default)]
    pub items: Vec<MenuItem>,
}

impl State {
    /// Whether Prism would let this action be used.
    pub fn can(&self, action: &str) -> bool {
        self.actions.get(action).copied().unwrap_or(false)
    }

    /// One of Prism's menus.
    pub fn menu(&self, name: &str) -> &[MenuItem] {
        self.menus.get(name).map_or(&[], Vec::as_slice)
    }

    /// The items of the accounts, which come before the first line in their menu.
    pub fn account_items(&self) -> &[MenuItem] {
        let items = self.menu("accounts");
        let is_account = |item: &MenuItem| item.title.is_some() && item.enabled;
        let count = items.iter().position(|item| !is_account(item));
        &items[..count.unwrap_or(items.len())]
    }
}

/// The value of settings, by the names that Prism's configuration files have for them.
pub type Values = HashMap<String, Value>;

/// Prism's own settings.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub values: Values,
    pub choices: Choices,
}

/// What can be chosen in the settings, and what is used if nothing is.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Choices {
    pub cats: Vec<Choice>,
    pub languages: Vec<Choice>,
    pub fonts: Vec<Choice>,
    pub paste_services: Vec<Choice>,
    /// How much memory this computer has, in MiB.
    pub memory: i64,
    pub meta_url: String,
    pub resource_url: String,
    pub libraries_url: String,
    pub user_agent: String,
    pub glfw: String,
    pub openal: String,
    pub downloads_java: bool,
    pub game_mode: bool,
    pub mango_hud: bool,
    pub version: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub id: String,
    pub name: String,
    /// Where a service is, if nothing else is set.
    pub address: String,
}

/// The instance that is being edited.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct InstanceDetails {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub folder: String,
    pub notes: String,
    /// The version of Minecraft.
    pub version: String,
    pub loaders: Vec<String>,
    pub running: bool,
    pub crashed: bool,
    pub last_played: String,
    pub last_duration: String,
    pub total_duration: String,
    /// Whether the game can open a world as soon as it starts.
    pub quick_play: bool,
    /// The names of the pages that this instance has, which depend on its version.
    pub pages: Vec<String>,
    pub accounts: Vec<Choice>,
    pub values: Values,
}

/// One of Prism's lists, such as the mods of an instance.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Page {
    pub title: String,
    pub rows: Vec<Row>,
    pub selection: Vec<String>,
    pub actions: HashMap<String, Action>,
    /// Whether a row was selected that Prism doesn't know about yet.
    #[serde(skip)]
    pub is_settling: bool,
}

/// An entry of a list. What it has depends on the list, and the rest is empty.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Row {
    pub key: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub authors: String,
    pub icon: String,
    /// Only for what can be disabled.
    pub enabled: Option<bool>,
    pub file: String,
    pub size: String,
    pub date: String,
    /// Where it was downloaded from.
    pub provider: String,
    pub problems: String,
    pub custom: bool,
    pub checked: bool,
    pub address: String,
    pub players: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Action {
    pub title: String,
    pub enabled: bool,
}

/// The modpack that an instance was made from.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Pack {
    pub instance: String,
    pub platform: String,
    pub name: String,
    pub version: String,
    /// Whether it came from a file, so that only another file can update it.
    pub is_local: bool,
    pub address: String,
    pub versions: Vec<String>,
    pub selected: i64,
    pub update_title: String,
    pub can_update: bool,
    pub can_reload: bool,
    pub changelog: String,
}

/// Lines to add to the log that is shown.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LogUpdate {
    pub instance: String,
    /// The file it is from. Empty for the log of the running game.
    pub source: String,
    pub sources: Vec<String>,
    /// Whether these lines replace all earlier ones.
    pub reset: bool,
    pub is_cut: bool,
    /// Prism's `MessageLevel`, and the text.
    pub lines: Vec<(i64, String)>,
}

/// One of Prism's dialogs that are made of pages: to download mods, or to add an instance.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Catalog {
    pub title: String,
    /// What is downloaded, such as "mods". Empty for a new instance.
    pub kind: String,
    pub pages: Vec<Source>,
    pub page: String,
    /// The title of the button that finishes the dialog.
    pub accept: String,
    pub can_accept: bool,
    /// Whether this is only about another version of one project.
    pub one_project: bool,
    pub list: Option<ProjectList>,
    pub sorts: Vec<String>,
    pub sort: i64,
    pub tabs: Vec<String>,
    pub tab: i64,
    pub buttons: Vec<PageButton>,
    pub filters: Vec<FilterGroup>,
    pub game_versions: Vec<String>,
    /// Empty if every version is fine.
    pub game_version: String,
    /// The names of what will be downloaded.
    pub chosen: Vec<String>,
    pub creation: Option<Creation>,
}

/// Where projects come from.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub icon: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProjectList {
    /// Changes when the rows get other numbers.
    pub serial: i64,
    pub rows: Vec<ProjectRow>,
    /// The number of the open one, or a negative number.
    pub current: i64,
    pub query: String,
    pub loading: bool,
    pub more: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProjectRow {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub installed: bool,
    pub chosen: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct PageButton {
    pub id: String,
    pub title: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct FilterGroup {
    pub title: String,
    pub options: Vec<FilterOption>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct FilterOption {
    pub index: i64,
    pub title: String,
    pub on: bool,
}

/// What only the dialog for a new instance has.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Creation {
    pub name: String,
    /// The name it gets if there is none.
    pub suggestion: String,
    pub group: String,
    pub groups: Vec<String>,
    /// Empty for the default icon.
    pub icon: String,
    pub is_import: bool,
    pub path: String,
    pub game: Option<GameChoice>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct GameChoice {
    pub kinds: Vec<Switch>,
    pub minecraft: VersionList,
    pub loaders: Vec<Switch>,
    pub loader: VersionList,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Switch {
    pub id: String,
    pub title: String,
    pub on: bool,
    pub icon: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct VersionList {
    pub versions: Vec<GameVersion>,
    pub selected: i64,
    pub loading: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct GameVersion {
    pub id: String,
    pub kind: String,
    pub recommended: bool,
    /// Only versions of Java have these.
    pub path: String,
    pub architecture: String,
}

/// The project that is open in a [`Catalog`].
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Project {
    pub open: bool,
    pub name: String,
    pub icon: String,
    pub versions: Vec<String>,
    pub version: i64,
    pub can_choose: bool,
    pub chosen: bool,
    pub text: Vec<Block>,
}

/// A paragraph, or something else between two of them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Block {
    pub kind: BlockKind,
    pub level: usize,
    /// What is in front of an item of a list.
    pub marker: String,
    pub center: bool,
    pub runs: Vec<Run>,
    pub images: Vec<Picture>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum BlockKind {
    #[default]
    Text,
    Heading,
    Item,
    Code,
    Rule,
    Images,
}

/// Text that looks the same from start to end.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub path: String,
    pub width: f32,
    pub height: f32,
    pub shown_width: f32,
    pub shown_height: f32,
    pub link: String,
}

/// What Prism would open a small dialog for.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Prompt {
    pub id: i64,
    pub title: String,
    pub status: String,
    pub details: String,
    /// From 0 to 1, or negative if nobody knows.
    pub progress: f32,
    /// The title of the button that stops the task. Empty if it can't be stopped.
    pub abort: String,
    pub can_abort: bool,
    /// Whether this asks what to do, rather than showing progress.
    pub review: bool,
    pub items: Vec<ReviewItem>,
    /// Whether this asks for a version.
    pub choice: bool,
    /// What there are versions of, such as mod loaders. Empty if there is only one thing.
    pub kinds: Vec<Switch>,
    pub versions: VersionList,
    pub can_accept: bool,
    /// What the dialog is made of, if it is none of the above.
    pub sheet: Option<Sheet>,
}

/// A dialog as a list of elements, see [`crate::sheet`].
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub title: String,
    /// Either `alert`, `form`, `wide`, `news` or `large`.
    pub size: String,
    pub symbol: String,
    pub takes_files: bool,
    pub elements: Vec<Element>,
    pub buttons: Vec<SheetButton>,
    /// The last thing done in it that this takes into account.
    #[serde(rename = "seq")]
    pub number: u64,
}

/// A part of a [`Sheet`]. What of this is used depends on its kind.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Element {
    pub kind: String,
    /// What to call it when something is done with it.
    pub id: String,
    pub title: String,
    pub detail: String,
    pub tone: String,
    pub blocks: Vec<Block>,
    pub value: String,
    pub placeholder: String,
    pub path: String,
    /// The button that belongs to it.
    pub press: String,
    pub unit: String,
    pub secure: bool,
    pub multiline: bool,
    pub enabled: bool,
    pub on: bool,
    /// Whether the end of a log is what matters.
    pub follow: bool,
    pub options: Vec<String>,
    pub selected: i64,
    pub number: i64,
    pub least: i64,
    pub most: i64,
    pub step: i64,
    pub progress: f32,
    pub width: f32,
    pub height: f32,
    pub rows: SheetRows,
    pub buttons: Vec<SheetButton>,
    pub elements: Vec<Element>,
    /// What is in the second column.
    pub right: Vec<Element>,
    /// The checkbox for all others.
    pub all: Option<Box<Element>>,
}

impl Default for Element {
    fn default() -> Self {
        Self {
            kind: String::new(),
            id: String::new(),
            title: String::new(),
            detail: String::new(),
            tone: String::new(),
            blocks: Vec::new(),
            value: String::new(),
            placeholder: String::new(),
            path: String::new(),
            press: String::new(),
            unit: String::new(),
            secure: false,
            multiline: false,
            enabled: true,
            on: false,
            follow: false,
            options: Vec::new(),
            selected: -1,
            number: 0,
            least: 0,
            most: 0,
            step: 1,
            progress: -1.,
            width: 0.,
            height: 0.,
            rows: SheetRows::default(),
            buttons: Vec::new(),
            elements: Vec::new(),
            right: Vec::new(),
            all: None,
        }
    }
}

impl Element {
    /// The lines of a log.
    pub(crate) fn lines(&self) -> std::str::Lines<'_> {
        self.value.lines()
    }
}

/// The rows of a list. There can be thousands, which are only needed as they scroll into view.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(from = "Vec<SheetRow>")]
pub struct SheetRows(pub Arc<Vec<SheetRow>>);

impl From<Vec<SheetRow>> for SheetRows {
    fn from(rows: Vec<SheetRow>) -> Self {
        Self(Arc::new(rows))
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SheetRow {
    pub key: String,
    pub title: String,
    pub detail: String,
    pub icon: String,
    pub selected: bool,
    pub enabled: bool,
    /// 0 if it is off, 2 if it is on, and 1 if only some of what is in it is.
    pub check: Option<i64>,
    pub depth: usize,
    pub folder: bool,
    pub open: bool,
    /// Whether a missing file was found.
    pub done: bool,
    pub link: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SheetButton {
    pub id: String,
    pub title: String,
    /// Either `default`, `cancel`, `destructive`, `side` or nothing.
    pub role: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ReviewItem {
    pub name: String,
    pub note: String,
    pub checked: bool,
    pub details: Vec<String>,
    /// What is new in this version.
    pub changes: Vec<Block>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
    /// The settings should be shown. The section can be empty.
    ShowSettings {
        section: String,
    },
    /// An instance should be shown, for editing or because its game started.
    ShowInstance {
        id: String,
        section: String,
    },
    /// The instance is gone, or has another id since it was renamed.
    InstanceClosed {
        id: String,
        #[serde(default)]
        new_id: String,
    },
    /// The game ended, and its log should close.
    InstanceEnded {
        id: String,
    },
    Settings(Box<Preferences>),
    Instance(Box<InstanceDetails>),
    Page {
        page: String,
        /// The instance that the list belongs to, if any.
        #[serde(default)]
        instance: String,
        #[serde(flatten)]
        content: Page,
    },
    Pack(Box<Pack>),
    Log(LogUpdate),
    /// Prism wants its main window to be in front.
    Present,
    State(Box<State>),
    /// A dialog of Prism's that has pages, for downloads or a new instance.
    Catalog(Box<Catalog>),
    /// What was chosen in it.
    CatalogProject(Box<Project>),
    CatalogClosed,
    /// Something that has to end or be answered first.
    Prompt(Box<Prompt>),
    PromptClosed {
        id: i64,
    },
    /// The windows should close until the game ends.
    Dismiss,
    /// Prism opened a window of its own, which should get the focus.
    WindowOpened {
        process: u32,
    },
    /// Prism has no windows left, and gives the focus back.
    WindowsClosed,
    /// The process ended. This is always the last event.
    #[serde(skip)]
    Exited {
        success: bool,
    },
}

/// The connection to a running Prism. All windows share it.
#[derive(Clone)]
pub struct Backend {
    shared: Rc<RefCell<Shared>>,
    /// The instance that everything is about, if any.
    instance: String,
}

struct Shared {
    stdin: Option<ChildStdin>,
    /// How many windows want to know the settings.
    watchers: usize,
    /// How many windows show the pages of an instance.
    instances: HashMap<String, usize>,
}

impl Backend {
    /// Starts Prism with the arguments of this program, such as `--dir`.
    pub fn start(
        arguments: impl Iterator<Item = String>,
    ) -> Result<(Self, UnboundedReceiver<Event>)> {
        let path = executable()?;
        let is_verbose = std::env::var_os("POLYHEDRON_VERBOSE").is_some();
        let mut child = Command::new(&path)
            .args(arguments)
            // Prism gives the focus back to this process.
            .env("POLYHEDRON_BRIDGE", std::process::id().to_string())
            // It only knows its own version.
            .env("POLYHEDRON_VERSION", env!("CARGO_PKG_VERSION"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // Prism also writes this to the logs folder.
            .stderr(if is_verbose {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .spawn()
            .with_context(|| format!("couldn't start {}", path.display()))?;

        let stdin = child.stdin.take();
        let stdout = child.stdout.take().context("Prism has no output")?;
        let (sender, receiver) = unbounded();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(event) => _ = sender.unbounded_send(event),
                    // Libraries may print, too.
                    Err(error) if line.starts_with('{') => {
                        eprintln!("polyhedron: couldn't understand Prism: {error}: {line}");
                    }
                    Err(_) => {}
                }
            }
            let success = child.wait().is_ok_and(|status| status.success());
            _ = sender.unbounded_send(Event::Exited { success });
        });
        Ok((Self::new(stdin), receiver))
    }

    /// A backend that ignores everything, for showing a state without Prism.
    pub fn disconnected() -> Self {
        Self::new(None)
    }

    fn new(stdin: Option<ChildStdin>) -> Self {
        Self {
            shared: Rc::new(RefCell::new(Shared {
                stdin,
                watchers: 0,
                instances: HashMap::new(),
            })),
            instance: String::new(),
        }
    }

    fn send(&mut self, mut message: Value) {
        if !self.instance.is_empty() {
            message["instance"] = json!(self.instance);
        }
        if let Some(stdin) = &mut self.shared.borrow_mut().stdin
            && let Err(error) = writeln!(stdin, "{message}").and_then(|()| stdin.flush())
        {
            eprintln!("polyhedron: couldn't reach Prism: {error}");
        }
    }

    /// Asks Prism to open its main window, which it may have closed while a game runs.
    pub fn present(&mut self) {
        self.send(json!({ "command": "present" }));
    }

    /// Asks to hear about the open prompt again.
    pub fn repeat_prompt(&mut self) {
        self.send(json!({ "command": "repeat-prompt" }));
    }

    /// Says where the window in front is on the desktop, so that dialogs open over it.
    pub fn set_bounds(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.send(json!({
            "command": "bounds",
            "x": x.round() as i64,
            "y": y.round() as i64,
            "width": width.round() as i64,
            "height": height.round() as i64,
        }));
    }

    /// Selects an instance.
    pub fn select(&mut self, id: &str) {
        self.send(json!({ "command": "select", "id": id }));
    }

    /// Does what a double click does: launch the instance, or show its log if it is running.
    pub fn activate(&mut self, id: &str) {
        self.send(json!({ "command": "activate", "id": id }));
    }

    /// Triggers an action of Prism's main window, by its name in `MainWindow.ui`.
    pub fn trigger(&mut self, action: &str) {
        self.send(json!({ "command": "trigger", "action": action }));
    }

    /// Triggers an action that is about a group.
    pub fn trigger_for_group(&mut self, action: &str, group: &str) {
        self.send(json!({ "command": "trigger", "action": action, "group": group }));
    }

    pub fn set_collapsed(&mut self, group: &str, collapsed: bool) {
        self.send(json!({ "command": "collapse", "group": group, "collapsed": collapsed }));
    }

    /// Moves an instance to another group.
    pub fn move_to_group(&mut self, id: &str, group: &str) {
        self.send(json!({ "command": "move", "id": id, "group": group }));
    }

    /// Imports modpacks, mods and other files.
    pub fn import(&mut self, paths: &[PathBuf]) {
        let paths: Vec<_> = paths.iter().map(|path| path.to_string_lossy()).collect();
        self.send(json!({ "command": "import", "paths": paths }));
    }

    /// Chooses an item of one of the [menus](State::menus).
    pub fn choose_menu_item(&mut self, id: &str) {
        self.send(json!({ "command": "menu-item", "item": id }));
    }

    /// Whether Prism should say what its settings are, and whenever they change. Every window that
    /// needs them says so, and that it doesn't anymore.
    pub fn watch_settings(&mut self, on: bool) {
        let changed = {
            let shared = &mut *self.shared.borrow_mut();
            let before = shared.watchers;
            shared.watchers = if on {
                before + 1
            } else {
                before.saturating_sub(1)
            };
            (before == 0) != (shared.watchers == 0)
        };
        if changed {
            self.send(json!({ "command": "watch-settings", "on": on }));
        }
    }

    /// Changes a setting of an instance, or of Prism if there is no id.
    pub fn set(&mut self, id: &str, key: &str, value: &Value) {
        self.send(json!({ "command": "set", "id": id, "key": key, "value": value }));
    }

    /// Says whether an instance has its own values for some settings. The gates are the settings
    /// that say so in its file.
    pub fn set_override(&mut self, id: &str, gates: &[&str], keys: &[&str], on: bool) {
        self.send(
            json!({ "command": "override", "id": id, "gates": gates, "keys": keys, "on": on }),
        );
    }

    /// Presses a button of one of Prism's settings pages, such as the one that looks for Java.
    pub fn press(&mut self, id: &str, page: &str, button: &str) {
        self.send(json!({ "command": "press", "id": id, "page": page, "button": button }));
    }

    /// Makes everything about this instance from now on.
    pub fn open_instance(&mut self, id: &str) {
        self.instance = id.to_owned();
        *self
            .shared
            .borrow_mut()
            .instances
            .entry(id.to_owned())
            .or_default() += 1;
        self.send(json!({ "command": "open-instance", "id": id }));
    }

    /// Says that a window doesn't show the instance anymore. There may be others.
    pub fn close_instance(&mut self) {
        let is_last = {
            let shared = &mut *self.shared.borrow_mut();
            let instances = &mut shared.instances;
            let count = instances.entry(self.instance.clone()).or_default();
            *count = count.saturating_sub(1);
            let is_last = *count == 0;
            if is_last {
                instances.remove(&self.instance);
            }
            is_last
        };
        if is_last {
            self.send(json!({ "command": "close-instance" }));
        }
        self.instance.clear();
    }

    /// Asks for a list, which arrives as an [`Event::Page`], now and whenever it changes.
    pub fn open_page(&mut self, page: &str) {
        self.send(json!({ "command": "open-page", "page": page }));
    }

    /// Closes the lists that aren't about an instance.
    pub fn close_global_pages(&mut self) {
        self.send(json!({ "command": "close-global-pages" }));
    }

    pub fn select_rows(&mut self, page: &str, rows: &[String]) {
        self.send(json!({ "command": "select-rows", "page": page, "rows": rows }));
    }

    /// Does something with the selected rows of a list.
    pub fn act(&mut self, page: &str, action: &str) {
        self.send(json!({ "command": "act", "page": page, "action": action }));
    }

    /// Does something with one row, whatever is selected.
    pub fn act_on(&mut self, page: &str, action: &str, row: &str) {
        self.send(json!({ "command": "act", "page": page, "action": action, "rows": [row] }));
    }

    pub fn rename_row(&mut self, page: &str, row: &str, name: &str) {
        self.send(json!({ "command": "rename-row", "page": page, "row": row, "name": name }));
    }

    /// Changes the name or the address of a server.
    pub fn edit_server(&mut self, row: &str, field: &str, value: &str) {
        self.send(json!({ "command": "edit-server", "row": row, "field": field, "value": value }));
    }

    pub fn set_notes(&mut self, text: &str) {
        self.send(json!({ "command": "notes", "text": text }));
    }

    pub fn rename_instance(&mut self, name: &str) {
        self.send(json!({ "command": "rename-instance", "name": name }));
    }

    /// Asks for a log, which arrives as [`Event::Log`]. An empty source is the running game.
    pub fn choose_log(&mut self, source: &str) {
        self.send(json!({ "command": "choose-log", "source": source }));
    }

    pub fn press_log_button(&mut self, button: &str) {
        self.send(json!({ "command": "press-log", "button": button }));
    }

    pub fn choose_pack_version(&mut self, index: usize) {
        self.send(json!({ "command": "choose-pack-version", "index": index }));
    }

    /// Does something in the dialog that [`Event::Catalog`] is about.
    pub fn browse(&mut self, act: &str, mut details: Value) {
        details["command"] = json!("catalog");
        details["act"] = json!(act);
        self.send(details);
    }

    /// Stops the task of a prompt.
    pub fn abort(&mut self, prompt: i64) {
        self.send(json!({ "command": "prompt-answer", "id": prompt }));
    }

    /// Answers a prompt, with the numbers of the items that stay.
    pub fn answer(&mut self, prompt: i64, accepted: bool, checked: &[usize]) {
        self.send(json!({
            "command": "prompt-answer", "id": prompt, "accepted": accepted, "checked": checked,
        }));
    }

    /// Does something in a prompt that is a sheet.
    pub fn answer_sheet(&mut self, prompt: i64, mut details: Value) {
        details["command"] = json!("prompt-answer");
        details["id"] = json!(prompt);
        self.send(details);
    }

    pub fn set_pack_address(&mut self, address: &str) {
        self.send(json!({ "command": "pack-address", "address": address }));
    }

    /// Does something in a prompt that asks for a version.
    pub fn choose_version(&mut self, prompt: i64, act: &str, text: &str) {
        self.send(json!({
            "command": "prompt-answer", "id": prompt, "act": act, "text": text,
        }));
    }

    /// Says that all windows were closed, to quit. Prism quits once its other windows and games are, too.
    pub fn close(&mut self) {
        self.send(json!({ "command": "close" }));
    }
}

/// Finds Prism: next to this program once installed, or else where `backend/build.sh` puts it.
fn executable() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("POLYHEDRON_BACKEND") {
        return Ok(path.into());
    }
    let relative = if cfg!(target_os = "macos") {
        "prismlauncher.app/Contents/MacOS/prismlauncher"
    } else if cfg!(target_os = "windows") {
        "prismlauncher.exe"
    } else {
        "prismlauncher"
    };
    let program = std::env::current_exe()?;
    let directory = program.parent().context("this program is nowhere")?;
    let build = concat!(env!("CARGO_MANIFEST_DIR"), "/backend/build/prism");
    [
        directory.join("../Helpers"),
        directory.join("backend"),
        PathBuf::from(build),
    ]
    .into_iter()
    .map(|directory| directory.join(relative))
    .find(|path| path.is_file())
    .context("Prism Launcher's backend isn't built yet. Run backend/build.sh first.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_what_prism_sends_without_a_selection_or_an_account() {
        let event = r#"{"event":"state","groups":[],"selection":{},"account":{},"actions":{"actionCAT":true},
            "cat":"","cat_opacity":1,"total_playtime":""}"#;
        let Ok(Event::State(state)) = serde_json::from_str(event) else {
            panic!("it should be a state");
        };
        assert!(state.selection.id.is_empty() && state.account.name.is_empty());
        assert!(state.actions["actionCAT"]);
    }

    #[test]
    fn understands_lists_and_logs() {
        let event = r#"{"event":"page","page":"mods","title":"Mods","selection":["a.jar"],
            "rows":[{"key":"a.jar","name":"A","enabled":false}],
            "actions":{"actionAddItem":{"title":"Add File","enabled":true}}}"#;
        let Ok(Event::Page { page, content, .. }) = serde_json::from_str(event) else {
            panic!("it should be a list");
        };
        assert_eq!(
            (page.as_str(), content.rows[0].enabled),
            ("mods", Some(false))
        );
        assert!(content.actions["actionAddItem"].enabled);

        let event = r#"{"event":"log","source":"","sources":[],"reset":true,"lines":[[6,"Hi"]]}"#;
        let Ok(Event::Log(log)) = serde_json::from_str(event) else {
            panic!("it should be a log");
        };
        assert_eq!(log.lines, [(6, "Hi".to_owned())]);
    }

    #[test]
    fn understands_separators() {
        let state = r#"{"menus":{"help":[
            {"id":"actionAbout","title":"About","enabled":true,"checked":false},{}]}}"#;
        let state: State = serde_json::from_str(state).expect("it should be a state");
        assert_eq!(state.menu("help")[1].title, None);
        assert!(state.menu("folders").is_empty());
    }

    #[test]
    fn an_instance_stays_open_for_the_other_windows_that_show_it() {
        let mut first = Backend::disconnected();
        let mut second = first.clone();
        first.open_instance("a");
        second.open_instance("a");
        first.close_instance();
        assert_eq!(second.shared.borrow().instances["a"], 1);
        second.close_instance();
        assert!(second.shared.borrow().instances.is_empty());
    }
}

//! The settings: what they are called, how they are changed, and how they are organized.
//!
//! The keys are the ones in Prism's configuration files.

use crate::{
    backend::{Choice, Choices},
    icons,
};
use havasu_ui::Symbol;

/// Settings that belong together.
pub struct Group {
    pub title: &'static str,
    pub note: &'static str,
    /// The settings that say whether an instance has its own values for this group.
    pub gates: &'static [&'static str],
    pub rows: &'static [Setting],
}

pub struct Setting {
    pub title: &'static str,
    pub detail: &'static str,
    pub control: Control,
    /// A switch that has to be on for this to do anything.
    pub needs: Option<&'static str>,
    pub place: Place,
}

/// Where a setting exists.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Everywhere,
    Linux,
    /// Only in Prism's own settings, and not in those of an instance.
    Global,
}

pub enum Control {
    Toggle(&'static str),
    /// A switch that is on when the setting is off, because its name in the file is a negation.
    Inverted(&'static str),
    Number {
        key: &'static str,
        range: (i64, i64),
        step: i64,
        unit: &'static str,
    },
    /// How much memory the game gets, up to what the computer has.
    Memory(&'static str),
    Percent(&'static str),
    Text(&'static str, Hint),
    /// Text that isn't shown.
    Secret(&'static str),
    /// Commands and arguments, which need the whole width.
    Code(&'static str, &'static str),
    /// A file or folder, with the button of a Prism page that chooses it.
    Path {
        key: &'static str,
        hint: Hint,
        page: &'static str,
        button: &'static str,
    },
    Choice(&'static str, &'static [(&'static str, &'static str)]),
    ChoiceOf(&'static str, fn(&Choices) -> &[Choice]),
    /// Buttons of a Prism page.
    Buttons(&'static str, &'static [(&'static str, &'static str)]),
    /// The names and values of environment variables.
    Variables(&'static str),
    /// Whether the windows are light or dark.
    Appearance,
    /// The accent color, out of a row of dots.
    Accent,
    /// The account an instance is played with.
    Account,
    /// What the game opens when it starts.
    QuickPlay,
}

/// What an empty text field shows.
#[derive(Clone, Copy)]
pub enum Hint {
    Fixed(&'static str),
    Of(fn(&Choices) -> &str),
    /// Where the chosen paste service is.
    PasteService,
}

impl Control {
    /// The settings that this control changes.
    pub fn keys(&'static self) -> &'static [&'static str] {
        match self {
            Self::Toggle(key)
            | Self::Inverted(key)
            | Self::Number { key, .. }
            | Self::Memory(key)
            | Self::Percent(key)
            | Self::Text(key, _)
            | Self::Secret(key)
            | Self::Code(key, _)
            | Self::Path { key, .. }
            | Self::Choice(key, _)
            | Self::ChoiceOf(key, _)
            | Self::Variables(key) => std::slice::from_ref(key),
            Self::Buttons(..)
            | Self::Appearance
            | Self::Accent
            | Self::Account
            | Self::QuickPlay => &[],
        }
    }
}

impl Setting {
    const fn new(title: &'static str, detail: &'static str, control: Control) -> Self {
        Self {
            title,
            detail,
            control,
            needs: None,
            place: Place::Everywhere,
        }
    }

    const fn needs(mut self, key: &'static str) -> Self {
        self.needs = Some(key);
        self
    }

    const fn only(mut self, place: Place) -> Self {
        self.place = place;
        self
    }

    pub fn is_shown(&self, is_instance: bool) -> bool {
        match self.place {
            Place::Everywhere => true,
            Place::Linux => cfg!(target_os = "linux"),
            Place::Global => !is_instance,
        }
    }

    /// Whether this is what someone looks for.
    pub fn matches(&self, query: &str) -> bool {
        let text = format!("{} {}", self.title, self.detail).to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|word| text.contains(word))
    }
}

const fn setting(title: &'static str, detail: &'static str, control: Control) -> Setting {
    Setting::new(title, detail, control)
}

const fn group(title: &'static str, note: &'static str, rows: &'static [Setting]) -> Group {
    Group {
        title,
        note,
        gates: &[],
        rows,
    }
}

const fn own(
    title: &'static str,
    note: &'static str,
    gates: &'static [&'static str],
    rows: &'static [Setting],
) -> Group {
    Group {
        title,
        note,
        gates,
        rows,
    }
}

const fn folder(
    title: &'static str,
    detail: &'static str,
    key: &'static str,
    button: &'static str,
) -> Setting {
    setting(
        title,
        detail,
        Control::Path {
            key,
            hint: Hint::Fixed("Default"),
            page: "launcher",
            button,
        },
    )
}

const fn number(key: &'static str, range: (i64, i64), step: i64, unit: &'static str) -> Control {
    Control::Number {
        key,
        range,
        step,
        unit,
    }
}

// The groups that both Prism's settings and those of an instance have.

static WINDOW: Group = own(
    "Game window",
    "",
    &["OverrideWindow", "OverrideMiscellaneous"],
    &[
        setting("Start maximized", "", Control::Toggle("LaunchMaximized")),
        setting(
            "Width",
            "Used when the game doesn’t start maximized.",
            number("MinecraftWinWidth", (1, 65536), 10, "px"),
        ),
        setting(
            "Height",
            "",
            number("MinecraftWinHeight", (1, 65536), 10, "px"),
        ),
        setting(
            "Hide the launcher while playing",
            "The window comes back when the game ends.",
            Control::Toggle("CloseAfterLaunch"),
        ),
        setting(
            "Quit the launcher when the game ends",
            "",
            Control::Toggle("QuitAfterGameStop"),
        ),
    ],
);

static LOG: Group = own(
    "Game log",
    "",
    &["OverrideConsole"],
    &[
        setting(
            "Show when the game starts",
            "",
            Control::Toggle("ShowConsole"),
        ),
        setting(
            "Show when the game crashes",
            "",
            Control::Toggle("ShowConsoleOnError"),
        ),
        setting(
            "Close when the game ends",
            "",
            Control::Toggle("AutoCloseConsole"),
        ),
    ],
);

static PLAY_TIME: Group = own(
    "Play time",
    "",
    &["OverrideGameTime"],
    &[
        setting("Record play time", "", Control::Toggle("RecordGameTime")),
        setting(
            "Show play time of instances",
            "",
            Control::Toggle("ShowGameTime"),
        ),
        setting(
            "Show play time of all instances together",
            "",
            Control::Toggle("ShowGlobalGameTime"),
        )
        .only(Place::Global),
        setting(
            "Always count in hours",
            "Never shows longer times in days.",
            Control::Toggle("ShowGameTimeWithoutDays"),
        )
        .only(Place::Global),
    ],
);

static MEMORY: Group = own(
    "Memory",
    "More isn’t always better: too much can make the game stutter. 4 GB suit most instances, and large modpacks may need 8.",
    &["OverrideMemory"],
    &[
        setting("Most the game may use", "", Control::Memory("MaxMemAlloc")),
        setting(
            "Reserved from the start",
            "",
            number("MinMemAlloc", (8, 1_048_576), 128, "MB"),
        ),
        setting(
            "Permanent generation",
            "Only matters for Java 7 and older.",
            number("PermGen", (4, 1_048_576), 8, "MB"),
        ),
        setting(
            "Warn if there isn’t enough free memory",
            "",
            Control::Toggle("LowMemWarning"),
        ),
    ],
);

static JAVA: Group = own(
    "Java installation",
    "",
    &["OverrideJavaLocation"],
    &[
        setting(
            "Java program",
            "Leave this empty to use one that fits the version of the game.",
            Control::Path {
                key: "JavaPath",
                hint: Hint::Fixed("Automatic"),
                page: "java",
                button: "javaBrowseBtn",
            },
        ),
        setting(
            "Find and test",
            "",
            Control::Buttons(
                "java",
                &[("Find…", "javaDetectBtn"), ("Test", "javaTestBtn")],
            ),
        ),
        setting(
            "Skip the compatibility check",
            "Launches even if this Java doesn’t fit the version of the game.",
            Control::Toggle("IgnoreJavaCompatibility"),
        ),
    ],
);

static JAVA_ARGUMENTS: Group = own(
    "Java arguments",
    "",
    &["OverrideJavaArgs"],
    &[setting(
        "Arguments",
        "Memory has its own settings above.",
        Control::Code("JvmArgs", "-XX:+UseZGC"),
    )],
);

static TWEAKS: Group = own(
    "Older versions",
    "",
    &["OverrideLegacySettings"],
    &[setting(
        "Repair online features",
        "Brings back skins and online play in versions whose servers are gone.",
        Control::Toggle("OnlineFixes"),
    )],
);

static LIBRARIES: Group = own(
    "Native libraries",
    "For systems on which the libraries that come with the game don’t work.",
    &["OverrideNativeWorkarounds"],
    &[
        setting(
            "Use the system’s GLFW",
            "",
            Control::Toggle("UseNativeGLFW"),
        ),
        setting(
            "Path of GLFW",
            "",
            Control::Text("CustomGLFWPath", Hint::Of(|choices| &choices.glfw)),
        )
        .needs("UseNativeGLFW"),
        setting(
            "Use the system’s OpenAL",
            "",
            Control::Toggle("UseNativeOpenAL"),
        ),
        setting(
            "Path of OpenAL",
            "",
            Control::Text("CustomOpenALPath", Hint::Of(|choices| &choices.openal)),
        )
        .needs("UseNativeOpenAL"),
    ],
);

static PERFORMANCE: Group = own(
    "Performance",
    "",
    &["OverridePerformance"],
    &[
        setting(
            "Use Feral GameMode",
            "",
            Control::Toggle("EnableFeralGamemode"),
        )
        .only(Place::Linux),
        setting("Show MangoHud", "", Control::Toggle("EnableMangoHud")).only(Place::Linux),
        setting(
            "Use the dedicated graphics card",
            "",
            Control::Toggle("UseDiscreteGpu"),
        )
        .only(Place::Linux),
        setting(
            "Use Zink",
            "Draws OpenGL with Vulkan.",
            Control::Toggle("UseZink"),
        )
        .only(Place::Linux),
    ],
);

static COMMANDS: Group = own(
    "Commands",
    "They can use $INST_NAME, $INST_ID, $INST_DIR, $INST_MC_DIR, $INST_JAVA and $INST_JAVA_ARGS.",
    &["OverrideCommands"],
    &[
        setting(
            "Before the game starts",
            "",
            Control::Code("PreLaunchCommand", ""),
        ),
        setting(
            "Wrapper",
            "A program that runs the game.",
            Control::Code("WrapperCommand", ""),
        ),
        setting(
            "After the game ends",
            "",
            Control::Code("PostExitCommand", ""),
        ),
    ],
);

static VARIABLES: Group = own(
    "Environment variables",
    "",
    &["OverrideEnv"],
    &[setting("Variables", "", Control::Variables("Env"))],
);

// The groups of Prism's own settings.

static UPDATES: Group = group(
    "Updates",
    "",
    &[
        setting(
            "Check for updates automatically",
            "",
            Control::Toggle("CheckForUpdates"),
        ),
        setting(
            "Check every",
            "",
            number("UpdateIntervalHours", (1, 168), 1, "hours"),
        )
        .needs("CheckForUpdates"),
    ],
);

static INSTANCES: Group = group(
    "Instances",
    "",
    &[
        setting(
            "Sort by",
            "",
            Control::Choice(
                "InstSortMode",
                &[("Name", "Name"), ("LastLaunch", "Last played")],
            ),
        ),
        setting(
            "When an instance is renamed",
            "",
            Control::Choice(
                "InstRenamingMode",
                &[
                    ("AskEverytime", "Ask about its folder"),
                    ("PhysicalDir", "Rename its folder, too"),
                    ("MetadataOnly", "Keep its folder"),
                ],
            ),
        ),
    ],
);

static LOOK: Group = group(
    "Look",
    "",
    &[
        setting(
            "Appearance",
            "System is light or dark along with the rest of the desktop.",
            Control::Appearance,
        ),
        setting(
            "Accent color",
            "For the selection and the most important buttons.",
            Control::Accent,
        ),
    ],
);

static CAT: Group = group(
    "Cat",
    "",
    &[
        setting("Show the cat", "", Control::Toggle("TheCat")),
        setting(
            "Which one",
            "",
            Control::ChoiceOf("BackgroundCat", |choices| &choices.cats),
        )
        .needs("TheCat"),
        setting("Opacity", "", Control::Percent("CatOpacity")).needs("TheCat"),
    ],
);

static DIALOGS: Group = group(
    "Language of dialogs",
    "For the windows Prism opens on top of this one, such as the icon picker.",
    &[
        setting(
            "Language",
            "",
            Control::ChoiceOf("Language", |choices| &choices.languages),
        ),
        setting(
            "Use the system’s formats",
            "For dates and numbers, instead of those of the language.",
            Control::Toggle("UseSystemLocale"),
        ),
    ],
);

static LOG_TEXT: Group = group(
    "Log text",
    "",
    &[
        setting(
            "Font",
            "",
            Control::ChoiceOf("ConsoleFont", |choices| &choices.fonts),
        ),
        setting("Size", "", number("ConsoleFontSize", (5, 32), 1, "pt")),
    ],
);

static JAVA_DOWNLOADS: Group = group(
    "Automatic Java",
    "",
    &[
        setting(
            "Choose a fitting Java for each instance",
            "",
            Control::Toggle("AutomaticJavaSwitch"),
        ),
        setting(
            "Download Java when it is missing",
            "",
            Control::Toggle("AutomaticJavaDownload"),
        )
        .needs("AutomaticJavaSwitch"),
        setting(
            "Help choosing Java at the start",
            "",
            Control::Inverted("IgnoreJavaWizard"),
        ),
    ],
);

static MODS: Group = group(
    "Mods and packs",
    "",
    &[
        setting(
            "Remember where they came from",
            "This is what makes updates possible.",
            Control::Inverted("ModMetadataDisabled"),
        ),
        setting(
            "Add the mods that others need",
            "",
            Control::Inverted("ModDependenciesDisabled"),
        ),
        setting(
            "Show what mods don’t work with",
            "",
            Control::Toggle("ShowModIncompat"),
        ),
        setting(
            "Offer updates when a modpack is added again",
            "",
            Control::Inverted("SkipModpackUpdatePrompt"),
        ),
    ],
);

static MANUAL_DOWNLOADS: Group = group(
    "Mods from the browser",
    "Some mods can only be downloaded from their own websites. The launcher finds them in your downloads.",
    &[
        folder("Downloads", "", "DownloadsDir", "downloadsDirBrowseBtn"),
        setting(
            "Look in folders inside it, too",
            "",
            Control::Toggle("DownloadsDirWatchRecursive"),
        ),
        setting(
            "Move files instead of copying them",
            "",
            Control::Toggle("MoveModsFromDownloadsDir"),
        ),
        setting(
            "Look for them on Modrinth first",
            "For mods of CurseForge packs that can’t be downloaded automatically.",
            Control::Toggle("FallbackMRBlockedMods"),
        ),
    ],
);

static FOLDERS: Group = group(
    "Folders",
    "What is already in a folder isn’t moved when you choose another.",
    &[
        folder("Instances", "", "InstanceDir", "instDirBrowseBtn"),
        folder("Shared mods", "", "CentralModsDir", "modsDirBrowseBtn"),
        folder("Icons", "", "IconsDir", "iconsDirBrowseBtn"),
        folder("Java", "", "JavaDir", "javaDirBrowseBtn"),
        folder("Skins", "", "SkinsDir", "skinsDirBrowseBtn"),
    ],
);

static TRANSFERS: Group = group(
    "Transfers",
    "",
    &[
        setting(
            "Downloads at the same time",
            "",
            number("NumberOfConcurrentDownloads", (1, 100), 1, ""),
        ),
        setting(
            "Tasks at the same time",
            "",
            number("NumberOfConcurrentTasks", (1, 100), 1, ""),
        ),
        setting(
            "Attempts after a failure",
            "",
            number("NumberOfManualRetries", (0, 100), 1, ""),
        ),
        setting(
            "Give up after",
            "",
            number("RequestTimeout", (0, 2_147_483), 10, "s"),
        ),
    ],
);

static PROXY: Group = group(
    "Proxy",
    "Only the launcher uses it. The game doesn’t.",
    &[
        setting(
            "Kind",
            "",
            Control::Choice(
                "ProxyType",
                &[
                    ("Default", "The system’s"),
                    ("None", "None"),
                    ("SOCKS5", "SOCKS5"),
                    ("HTTP", "HTTP"),
                ],
            ),
        ),
        setting(
            "Address",
            "",
            Control::Text("ProxyAddr", Hint::Fixed("127.0.0.1")),
        )
        .needs("ProxyType"),
        setting("Port", "", number("ProxyPort", (1, 65535), 1, "")).needs("ProxyType"),
        setting(
            "User name",
            "",
            Control::Text("ProxyUser", Hint::Fixed("None")),
        )
        .needs("ProxyType"),
        setting(
            "Password",
            "Prism stores this as plain text.",
            Control::Secret("ProxyPass"),
        )
        .needs("ProxyType"),
    ],
);

static SHARING: Group = group(
    "Sharing logs",
    "",
    &[
        setting(
            "Upload to",
            "",
            Control::ChoiceOf("PastebinType", |choices| &choices.paste_services),
        ),
        setting(
            "Address",
            "For a server of your own.",
            Control::Text("PastebinCustomAPIBase", Hint::PasteService),
        ),
    ],
);

static SERVERS: Group = group(
    "Servers",
    "Only change these if you know that you need to.",
    &[
        setting(
            "Versions",
            "",
            Control::Text("MetaURLOverride", Hint::Of(|choices| &choices.meta_url)),
        ),
        setting(
            "Game files",
            "",
            Control::Text(
                "ResourceURLOverride",
                Hint::Of(|choices| &choices.resource_url),
            ),
        ),
        setting(
            "Libraries of old Forge versions",
            "",
            Control::Text(
                "LegacyFMLLibsURLOverride",
                Hint::Of(|choices| &choices.libraries_url),
            ),
        ),
        setting(
            "User agent",
            "",
            Control::Text("UserAgentOverride", Hint::Of(|choices| &choices.user_agent)),
        ),
    ],
);

static KEYS: Group = group(
    "Keys",
    "They replace the ones that come with the launcher.",
    &[
        setting(
            "Microsoft client ID",
            "",
            Control::Text("MSAClientIDOverride", Hint::Fixed("Default")),
        ),
        setting("CurseForge key", "", Control::Secret("FlameKeyOverride")),
        setting("Modrinth token", "", Control::Secret("ModrinthToken")),
        setting(
            "Technic client ID",
            "",
            Control::Text("TechnicClientID", Hint::Fixed("Default")),
        ),
    ],
);

static LOG_LIMIT: Group = group(
    "Log size",
    "",
    &[
        setting(
            "Lines to keep",
            "",
            number("ConsoleMaxLines", (10_000, 1_000_000), 10_000, ""),
        ),
        setting(
            "Stop when there are more",
            "Otherwise, the oldest lines go.",
            Control::Toggle("ConsoleOverflowStop"),
        ),
    ],
);

const fn tool(title: &'static str, key: &'static str, browse: &'static str) -> Setting {
    setting(
        title,
        "",
        Control::Path {
            key,
            hint: Hint::Fixed("Not set"),
            page: "tools",
            button: browse,
        },
    )
}

static TOOLS: Group = group(
    "Tools",
    "",
    &[
        tool("JSON editor", "JsonEditor", "jsonEditorBrowseBtn"),
        tool("MCEdit", "MCEditPath", "mceditPathBtn"),
        tool("JProfiler", "JProfilerPath", "jprofilerPathBtn"),
        tool("VisualVM", "JVisualVMPath", "jvisualvmPathBtn"),
        setting(
            "Test",
            "",
            Control::Buttons(
                "tools",
                &[
                    ("MCEdit", "mceditCheckBtn"),
                    ("JProfiler", "jprofilerCheckBtn"),
                    ("VisualVM", "jvisualvmCheckBtn"),
                ],
            ),
        ),
    ],
);

// The groups that only an instance has.

static START: Group = group(
    "Start",
    "",
    &[
        setting("Play as", "", Control::Account),
        setting("Open right away", "", Control::QuickPlay),
    ],
);

static DATA_PACKS: Group = group(
    "Data packs for all worlds",
    "Needs a mod that reads them from this folder, such as Global Packs.",
    &[
        setting(
            "Use a shared folder",
            "",
            Control::Toggle("GlobalDataPacksEnabled"),
        ),
        setting(
            "Folder",
            "Inside the folder of the game.",
            Control::Text("GlobalDataPacksPath", Hint::Fixed("datapacks")),
        )
        .needs("GlobalDataPacksEnabled"),
    ],
);

/// A page of the settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    General,
    Appearance,
    Accounts,
    Game,
    Java,
    Content,
    Files,
    Network,
    Advanced,
}

impl Section {
    pub const ALL: [Self; 9] = [
        Self::General,
        Self::Appearance,
        Self::Accounts,
        Self::Game,
        Self::Java,
        Self::Content,
        Self::Files,
        Self::Network,
        Self::Advanced,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Accounts => "Accounts",
            Self::Game => "Game",
            Self::Java => "Java & Memory",
            Self::Content => "Mods & Packs",
            Self::Files => "Files & Downloads",
            Self::Network => "Network",
            Self::Advanced => "Advanced",
        }
    }

    pub fn symbol(self) -> Symbol {
        match self {
            Self::General => icons::GENERAL,
            Self::Appearance => icons::APPEARANCE,
            Self::Accounts => icons::ACCOUNTS,
            Self::Game => icons::GAME,
            Self::Java => icons::JAVA,
            Self::Content => icons::CONTENT,
            Self::Files => icons::DOWNLOAD,
            Self::Network => icons::NETWORK,
            Self::Advanced => icons::ADVANCED,
        }
    }

    pub fn groups(self) -> &'static [&'static Group] {
        match self {
            Self::General => const { &[&INSTANCES, &PLAY_TIME, &UPDATES] },
            Self::Appearance => const { &[&LOOK, &CAT, &DIALOGS, &LOG_TEXT] },
            Self::Accounts => &[],
            Self::Game => const { &[&WINDOW, &LOG, &PERFORMANCE, &TWEAKS, &LIBRARIES] },
            Self::Java => const { &[&MEMORY, &JAVA_DOWNLOADS, &JAVA, &JAVA_ARGUMENTS] },
            Self::Content => const { &[&MODS, &MANUAL_DOWNLOADS] },
            Self::Files => const { &[&FOLDERS, &TRANSFERS] },
            Self::Network => const { &[&PROXY, &SHARING, &SERVERS, &KEYS] },
            Self::Advanced => const { &[&COMMANDS, &VARIABLES, &TOOLS, &LOG_LIMIT] },
        }
    }
}

/// The parts of the settings of an instance.
pub static INSTANCE_SETTINGS: [(&str, &[&Group]); 3] = [
    (
        "Game",
        &[
            &START,
            &WINDOW,
            &LOG,
            &PLAY_TIME,
            &DATA_PACKS,
            &PERFORMANCE,
            &TWEAKS,
        ],
    ),
    ("Java & Memory", &[&MEMORY, &JAVA, &JAVA_ARGUMENTS]),
    ("Advanced", &[&COMMANDS, &VARIABLES, &LIBRARIES]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn check(groups: impl Iterator<Item = &'static Group>) {
        let mut keys = HashSet::new();
        for group in groups {
            for row in group.rows {
                for key in row.control.keys() {
                    assert!(keys.insert(*key), "{key} is there twice");
                }
            }
        }
    }

    #[test]
    fn every_setting_has_one_place() {
        check(
            Section::ALL
                .iter()
                .flat_map(|section| section.groups())
                .copied(),
        );
        check(
            INSTANCE_SETTINGS
                .iter()
                .flat_map(|(_, groups)| *groups)
                .copied(),
        );
    }

    #[test]
    fn finds_settings_by_any_of_their_words() {
        assert!(MEMORY.rows[0].matches("game MOST"));
        assert!(!MEMORY.rows[0].matches("most cats"));
    }
}

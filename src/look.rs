//! What the windows look like, which Prism knows nothing about: light or dark, and the accent color.

use havasu_ui::{
    Appearance,
    gpui::{App, Global, Rgba, rgb},
    set_accent_color, set_appearance,
};
use serde_json::{Value, json};
use std::path::PathBuf;

/// A color for what is selected and what matters most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Accent {
    #[default]
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
    Red,
    Orange,
    Yellow,
    Graphite,
}

impl Accent {
    pub const ALL: [Self; 9] = [
        Self::Green,
        Self::Teal,
        Self::Blue,
        Self::Purple,
        Self::Pink,
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Graphite,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Green => "Green",
            Self::Teal => "Teal",
            Self::Blue => "Blue",
            Self::Purple => "Purple",
            Self::Pink => "Pink",
            Self::Red => "Red",
            Self::Orange => "Orange",
            Self::Yellow => "Yellow",
            Self::Graphite => "Graphite",
        }
    }

    /// The color itself, a lighter and a darker one for icons on dark and on light surfaces, and
    /// one for what is on top of the color.
    fn shades(self) -> [u32; 4] {
        match self {
            Self::Green => [0x96db5a, 0xb4f086, 0x3b850d, 0x1e6100],
            Self::Teal => [0x4fd6c9, 0x8ceae0, 0x0b7d72, 0x00453f],
            Self::Blue => [0x2f8fff, 0x7cbcff, 0x0068d6, 0xffffff],
            Self::Purple => [0x9566f5, 0xc4a8ff, 0x6b3fd1, 0xffffff],
            Self::Pink => [0xff7ab5, 0xffa9cf, 0xc42a6d, 0x5e002e],
            Self::Red => [0xf2504a, 0xff958f, 0xc62a22, 0xffffff],
            Self::Orange => [0xff9f43, 0xffc183, 0xb05800, 0x552900],
            Self::Yellow => [0xf5cf45, 0xf8df84, 0x846400, 0x4a3a00],
            Self::Graphite => [0xa0a4ab, 0xc3c6cc, 0x5b6068, 0x1d2024],
        }
    }

    pub fn color(self) -> Rgba {
        rgb(self.shades()[0])
    }

    pub fn icon(self, is_dark: bool) -> Rgba {
        rgb(self.shades()[if is_dark { 1 } else { 2 }])
    }

    pub fn on_color(self) -> Rgba {
        rgb(self.shades()[3])
    }
}

pub const APPEARANCES: [(Appearance, &str); 3] = [
    (Appearance::System, "System"),
    (Appearance::Light, "Light"),
    (Appearance::Dark, "Dark"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub appearance: Appearance,
    pub accent: Accent,
}

/// The file it is saved in, if it should be.
struct Saved(PathBuf);

impl Global for Look {}
impl Global for Saved {}

impl Look {
    pub fn of(cx: &App) -> Self {
        cx.try_global().copied().unwrap_or_default()
    }

    /// Applies what was saved, which is next to Prism's own settings. The arguments are those of
    /// this program.
    pub fn load(arguments: impl Iterator<Item = String>, cx: &mut App) {
        let mut look = Self::default();
        if let Some(path) = data_folder(arguments).map(|folder| folder.join("interface.json")) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                look = Self::parse(&text);
            }
            cx.set_global(Saved(path));
        }
        look.apply(cx);
    }

    /// Shows this look in all windows and saves it.
    pub fn set(self, cx: &mut App) {
        if self == Self::of(cx) {
            return;
        }
        self.apply(cx);
        if let Some(Saved(path)) = cx.try_global()
            && let Err(error) = std::fs::write(path, format!("{:#}\n", self.describe()))
        {
            eprintln!("polyhedron: couldn't save {}: {error}", path.display());
        }
    }

    /// Shows this look in all windows.
    pub fn apply(self, cx: &mut App) {
        cx.set_global(self);
        set_appearance(cx, self.appearance);
        set_accent_color(cx, self.accent.color());
    }

    /// What Prism calls the theme that fits, for the dialogs that it still draws itself.
    pub fn prism_theme(self) -> &'static str {
        match self.appearance {
            Appearance::System => "system",
            Appearance::Light => "bright",
            Appearance::Dark => "dark",
        }
    }

    fn describe(self) -> Value {
        let appearance = APPEARANCES
            .iter()
            .find(|(appearance, _)| *appearance == self.appearance)
            .map(|(_, name)| name);
        json!({ "appearance": appearance, "accent": self.accent.name() })
    }

    /// Whatever isn't understood keeps its default.
    fn parse(text: &str) -> Self {
        let value: Value = serde_json::from_str(text).unwrap_or_default();
        let appearance = APPEARANCES
            .iter()
            .find(|(_, name)| value["appearance"] == *name)
            .map(|(appearance, _)| *appearance);
        let accent = Accent::ALL
            .into_iter()
            .find(|accent| value["accent"] == accent.name());
        Self {
            appearance: appearance.unwrap_or_default(),
            accent: accent.unwrap_or_default(),
        }
    }
}

/// Where Prism keeps its data.
fn data_folder(mut arguments: impl Iterator<Item = String>) -> Option<PathBuf> {
    while let Some(argument) = arguments.next() {
        if argument == "--dir" || argument == "-d" {
            return arguments.next().map(PathBuf::from);
        }
        if let Some(folder) = argument.strip_prefix("--dir=") {
            return Some(folder.into());
        }
    }
    let variable = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let folder = if cfg!(target_os = "macos") {
        variable("HOME")?.join("Library/Application Support")
    } else if cfg!(target_os = "windows") {
        variable("APPDATA")?
    } else {
        variable("XDG_DATA_HOME").or_else(|| Some(variable("HOME")?.join(".local/share")))?
    };
    Some(folder.join("PolyhedronLauncher"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_writes() {
        for (appearance, _) in APPEARANCES {
            for accent in Accent::ALL {
                let look = Look { appearance, accent };
                assert_eq!(Look::parse(&look.describe().to_string()), look);
            }
        }
        assert_eq!(Look::parse("nonsense"), Look::default());
        assert_eq!(
            Look::parse(r#"{ "accent": "Blue", "appearance": 3 }"#).accent,
            Accent::Blue
        );
    }

    #[test]
    fn follows_the_folder_that_prism_is_given() {
        let folder = |arguments: &[&str]| data_folder(arguments.iter().map(ToString::to_string));
        assert_eq!(folder(&["--dir", "/a"]), Some("/a".into()));
        assert_eq!(folder(&["-l", "x", "--dir=/b"]), Some("/b".into()));
    }

    /// Icons and labels need enough contrast with what they are on.
    #[test]
    fn every_accent_is_readable() {
        let luminance = |color: Rgba| {
            let linear = |value: f32| {
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
        };
        let contrast = |a, b| {
            let (a, b) = (luminance(a), luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for accent in Accent::ALL {
            let name = accent.name();
            for (what, value, least) in [
                ("dark", contrast(accent.icon(true), rgb(0x222222)), 4.5),
                ("light", contrast(accent.icon(false), rgb(0xf5f5f7)), 4.),
                ("on", contrast(accent.on_color(), accent.color()), 3.),
            ] {
                assert!(value >= least, "{name} {what} has a contrast of {value}");
            }
        }
    }
}

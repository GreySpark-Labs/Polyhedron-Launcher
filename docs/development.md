# How Polyhedron Launcher works

[Prism Launcher](https://prismlauncher.org) with a liquid glass interface, drawn with [Havasu UI](https://github.com/pinaltech/Havasu-UI).

Two programs work together:

- **`backend/PrismLauncher`** is Prism 11.0.2 with small changes. It still creates its main window, but never shows it. Everything it does, from launching games to renaming mods, is Prism's own code.
- **`src`** draws the windows in its place, and starts Prism.

They exchange JSON, one object per line, over Prism's standard input and output. `launcher/polyhedron/Bridge.cpp` describes what the hidden window would show, and triggers that window's own actions. `src/backend.rs` is the other end.

| Part | Backend, in `launcher/polyhedron` | Interface, in `src` |
| --- | --- | --- |
| Main window | `Bridge.cpp` | `view.rs`, `library.rs`, `sidebar.rs` |
| Which windows are open | `Bridge.cpp` | `windows.rs` |
| Menu bar, shortcuts, menu in the Dock | `Bridge.cpp`, which describes Prism's menus | `menu_bar.rs` |
| Settings | `Settings.cpp` | `preferences.rs`, `form.rs`, `look.rs` |
| Pages of an instance, accounts, downloaded Java | `Pages.cpp`, which runs Prism's pages without showing them | `editor.rs`, `page.rs` |
| Choosing a mod loader or version | `Dialogs.cpp` | `chooser.rs` |
| Every other dialog, questions, the setup at the first start | `Sheets.cpp`, which runs them without showing them | `sheet.rs` |
| Downloads, new instances, progress, reviews | `Dialogs.cpp`, which runs Prism's dialogs without showing them | `browse.rs`, `rich_text.rs`, `prompt.rs` |

Every window has a `Launcher` of its own, and all of them share the connection to Prism. Messages about an instance carry its id, because several can be open at once.

Whether the windows are light or dark and their accent color are the interface's own settings. `look.rs` keeps them in `interface.json`, next to Prism's `prismlauncher.cfg`, and `theme.rs` has the colors. Prism's own dialogs get the theme that fits.

`src/catalog.rs` lists every setting with its title, its control and Prism's name for it. A new setting needs a line there, and its name in the list at the top of `Settings.cpp`.

No window of Prism ever shows. `Sheets.cpp` catches every dialog that Prism opens, keeps it off the screen, and describes it as a list of elements such as fields, lists and buttons. `sheet.rs` draws them, and sends back what someone types or presses. Dialogs it doesn't know are described from the widgets in them. Only the system's own panels, for choosing files and colors, are left as they are.

The backend still needs Qt. Prism's models, downloads, sign-in and launching are written with it, and `Pages.cpp`, `Dialogs.cpp` and `Sheets.cpp` read its hidden widgets.

`backend/PrismLauncher` is a copy of the `11.0.2` release with these changes in it. Comparing it with that release of Prism shows them.

## Building

Cargo downloads [Havasu UI](https://github.com/pinaltech/Havasu-UI), at the commit in `Cargo.lock`. `cargo update -p havasu_ui` gets the newest one. The backend needs git, CMake, Ninja, pkg-config, Qt 6, libarchive and a JDK from 17 to 25.

```bash
backend/build.sh
```

```bash
cargo run --release
```

On macOS, `./bundle.sh` makes `target/Polyhedron Launcher.app`. It uses the Qt installed on this Mac, so it doesn't run on others yet.

## Data

Instances are in Polyhedron's own folder, on macOS `~/Library/Application Support/PolyhedronLauncher`. The first start offers to copy everything from Prism. `--dir <folder>` uses another folder.

## Variables

| Variable | Effect |
| --- | --- |
| `CURSEFORGE_API_KEY`, `MSA_CLIENT_ID` | Keys for `backend/build.sh` to build in |
| `POLYHEDRON_BACKEND` | Path of the Prism program to start |
| `POLYHEDRON_VERBOSE` | Shows Prism's log in the terminal |
| `POLYHEDRON_SNAPSHOT_STATE` | A saved `state` message for `cargo test --test snapshot` to draw |
| `POLYHEDRON_SNAPSHOT_SHEETS` | A folder of saved `prompt` messages for it to draw |

## Before sharing builds

- Prism asks forks to use their own API keys. CurseForge is off until there is a key. Signing in still uses Prism's Microsoft client ID, so get your own and set `MSA_CLIENT_ID`.
- Prism is GPL-3.0-only, and so is Polyhedron. Its source has to come with it.

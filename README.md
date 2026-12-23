<p align="center">
  <img src="assets/icon.svg" width="160" height="160" alt="Polyhedron Launcher app icon">
</p>

<h1 align="center">Polyhedron Launcher</h1>

<p align="center"><strong>Prism Launcher with a liquid glass interface.</strong></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--only-69aa31" alt="License: GPL-3.0-only"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/version-0.1.0-69aa31" alt="Version 0.1.0"></a>
</p>

Polyhedron is a Minecraft launcher for managing instances, mods and accounts. [Prism Launcher](https://prismlauncher.org) does the work in the background, and Polyhedron replaces its windows with a new interface written in Rust with [Havasu UI](https://github.com/pinaltech/Havasu-UI).

## Build

You need [Rust](https://rustup.rs). Cargo downloads [Havasu UI](https://github.com/pinaltech/Havasu-UI) by itself.

Then follow the steps for your system. Polyhedron is developed on macOS, and the Windows and Linux builds haven't been tested yet.

### macOS

Install Xcode and [Homebrew](https://brew.sh), then:

```sh
brew install cmake ninja pkgconf qt libarchive openjdk@21
backend/build.sh
./bundle.sh
```

The app is `target/Polyhedron Launcher.app`. It only runs on the Mac that built it.

### Windows

Install [MSYS2](https://www.msys2.org), a JDK from 17 to 25, and the Visual Studio Build Tools with the C++ workload and the Windows SDK. In the MSYS2 UCRT64 terminal:

```sh
pacman -S --needed git mingw-w64-ucrt-x86_64-{toolchain,cmake,ninja,pkgconf,qt6-base,qt6-svg,qt6-imageformats,qt6-networkauth,libarchive}
export PATH="$PATH:$(cygpath "$USERPROFILE")/.cargo/bin"
backend/build.sh
cargo run --release
```

### Linux

On Debian or Ubuntu:

```sh
sudo apt install build-essential git cmake ninja-build pkg-config openjdk-21-jdk \
  qt6-base-dev qt6-svg-dev qt6-networkauth-dev libarchive-dev gamemode-dev zlib1g-dev \
  libgl1-mesa-dev libvulkan-dev libfontconfig-dev libxkbcommon-x11-dev libxcb1-dev
backend/build.sh
cargo run --release
```

Other distributions need the same libraries under their own package names.

See [docs/development.md](docs/development.md) for how it works inside.

## Support Prism Launcher

If you like Polyhedron, please [support Prism Launcher](https://opencollective.com/prismlauncher). Polyhedron wouldn't exist without it.

Thank you to [everyone who has contributed to Prism Launcher](https://github.com/PrismLauncher/PrismLauncher/graphs/contributors) for their work.

Polyhedron is a separate project, not made or endorsed by the Prism Launcher team. Like Prism, it is licensed under [GPL-3.0-only](LICENSE).

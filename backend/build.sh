#!/bin/sh
# Builds Prism Launcher as Polyhedron's backend. Needs git, CMake, Ninja, pkg-config, Qt 6 and libarchive.
# The few smaller libraries that Prism needs are built into build/deps, so nothing is installed system-wide.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
deps="$here/build/deps"
src="$here/build/deps-src"
mkdir -p "$deps" "$src"

if command -v brew >/dev/null 2>&1; then
    brew_prefix=$(brew --prefix)
    prefixes="$deps;$brew_prefix;$brew_prefix/opt/libarchive"
    export PKG_CONFIG_PATH="$deps/lib/pkgconfig:$brew_prefix/opt/libarchive/lib/pkgconfig:${PKG_CONFIG_PATH:-}"
else
    prefixes="$deps"
    export PKG_CONFIG_PATH="$deps/lib/pkgconfig:$deps/lib64/pkgconfig:${PKG_CONFIG_PATH:-}"
fi

# Prism's launch helpers use applets, which JDK 26 removed.
if [ -z "${JAVA_HOME:-}" ] && command -v brew >/dev/null 2>&1; then
    for version in 21 17 25; do
        candidate="$brew_prefix/opt/openjdk@$version/libexec/openjdk.jdk/Contents/Home"
        if [ -d "$candidate" ]; then
            export JAVA_HOME="$candidate"
            break
        fi
    done
fi

# dependency <name> <repository> <tag> [cmake options...]
dependency() {
    name=$1 repository=$2 tag=$3
    shift 3
    [ -e "$deps/.$name-$tag" ] && return
    rm -rf "${src:?}/$name"
    git -c advice.detachedHead=false clone -q --depth 1 --branch "$tag" "$repository" "$src/$name"
    cmake -S "$src/$name" -B "$src/$name/build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_INSTALL_PREFIX="$deps" -DCMAKE_PREFIX_PATH="$prefixes" -DBUILD_SHARED_LIBS=OFF \
        -DBUILD_TESTING=OFF -DCMAKE_POLICY_VERSION_MINIMUM=3.5 "$@"
    cmake --build "$src/$name/build"
    cmake --install "$src/$name/build"
    touch "$deps/.$name-$tag"
}
dependency ecm https://github.com/KDE/extra-cmake-modules v6.10.0 -DBUILD_HTML_DOCS=OFF -DBUILD_MAN_DOCS=OFF
dependency cmark https://github.com/commonmark/cmark 0.31.1
dependency qrencode https://github.com/fukuchi/libqrencode v4.1.1 -DWITH_TOOLS=NO -DWITHOUT_PNG=ON
dependency tomlplusplus https://github.com/marzer/tomlplusplus v3.4.0

# CurseForge requires every derivative of Prism to use a key of its own, so there is none by default,
# and Prism then hides its CurseForge features.
cmake -S "$here/PrismLauncher" -B "$here/build/prism" -G Ninja \
    -DCMAKE_BUILD_TYPE="${BUILD_TYPE:-Release}" \
    -DCMAKE_PREFIX_PATH="$prefixes" \
    -DBUILD_TESTING=OFF \
    -DENABLE_LTO=OFF -DACTOOL_EXE=OFF \
    -DMACOSX_SPARKLE_UPDATE_PUBLIC_KEY= -DMACOSX_SPARKLE_UPDATE_FEED_URL= \
    -DLauncher_BUILD_PLATFORM=polyhedron \
    -DLauncher_CURSEFORGE_API_KEY="${CURSEFORGE_API_KEY:-}" \
    ${MSA_CLIENT_ID:+-DLauncher_MSA_CLIENT_ID="$MSA_CLIENT_ID"}
cmake --build "$here/build/prism"

# Prism looks for its Java helpers next to its program, but only installing it would put them there.
if [ "$(uname)" = Darwin ]; then
    mkdir -p "$here/build/prism/prismlauncher.app/Contents/MacOS/jars"
    cp "$here/build/prism/jars/"*.jar "$here/build/prism/prismlauncher.app/Contents/MacOS/jars/"
fi

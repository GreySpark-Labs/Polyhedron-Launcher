#!/bin/sh
# Puts the launcher and its backend into "target/Polyhedron Launcher.app". Run backend/build.sh first.
# The backend still uses the Qt that it was built with, so the app only works on this Mac.
set -eu
cd "$(dirname "$0")"
profile=${PROFILE:-release}
if [ "$profile" = release ]; then cargo build --release; else cargo build; profile=debug; fi

app="target/Polyhedron Launcher.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Helpers" "$app/Contents/Resources"
cp "target/$profile/polyhedron-launcher" "$app/Contents/MacOS/"
cp -R backend/build/prism/prismlauncher.app "$app/Contents/Helpers/"
# Prism's alerts show the icon of its own bundle.
for bundle in "$app" "$app/Contents/Helpers/prismlauncher.app"; do
    mkdir -p "$bundle/Contents/Resources"
    cp assets/icon.icns "$bundle/Contents/Resources/polyhedron.icns"
done
plutil -remove CFBundleIconName "$app/Contents/Helpers/prismlauncher.app/Contents/Info.plist" || true
plutil -replace CFBundleIconFile -string polyhedron "$app/Contents/Helpers/prismlauncher.app/Contents/Info.plist"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>polyhedron-launcher</string>
    <key>CFBundleIconFile</key><string>polyhedron</string>
    <key>CFBundleIdentifier</key><string>dev.polyhedron.launcher</string>
    <key>CFBundleName</key><string>Polyhedron Launcher</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSMicrophoneUsageDescription</key><string>A Minecraft mod wants to access your microphone.</string>
</dict>
</plist>
PLIST
codesign --force --deep --sign - "$app"
echo "$app"

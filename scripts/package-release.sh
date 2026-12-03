#!/usr/bin/env bash
# ------------------------------------------
# Package a built `kerminal` release binary into a distributable archive.
# Usage: scripts/package-release.sh <linux|macos|windows> <target-triple> <asset-suffix> <version>
# Example: scripts/package-release.sh linux x86_64-unknown-linux-gnu linux-x86_64 2.8.0
# Output:  dist/kerminal-<version>-<asset-suffix>.(tar.gz|zip)
# ------------------------------------------
set -euo pipefail

if [[ $# -ne 4 ]]; then
    echo "Usage: $0 <linux|macos|windows> <target-triple> <asset-suffix> <version>"
    exit 1
fi

PLATFORM="$1"
TARGET="$2"
SUFFIX="$3"
VERSION="$4"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$ROOT/target/$TARGET/release"
DIST="$ROOT/dist"
STAGE="$DIST/stage-$SUFFIX"
ARCHIVE_BASE="kerminal-$VERSION-$SUFFIX"
RELEASE_DATE="$(date -u +%Y-%m-%d)"

rm -rf "$STAGE"
mkdir -p "$STAGE" "$DIST"

package_linux() {
    install -Dm755 "$BIN_DIR/kerminal" "$STAGE/kerminal"
    strip "$STAGE/kerminal" || true

    install -Dm644 "$ROOT/packaging/linux/com.klpod221.Kerminal.desktop" \
        "$STAGE/share/applications/com.klpod221.Kerminal.desktop"
    install -Dm644 "$ROOT/packaging/linux/com.klpod221.Kerminal.metainfo.xml" \
        "$STAGE/share/metainfo/com.klpod221.Kerminal.metainfo.xml"
    sed -i "s/@VERSION@/$VERSION/g; s/@DATE@/$RELEASE_DATE/g" \
        "$STAGE/share/metainfo/com.klpod221.Kerminal.metainfo.xml"

    install -Dm644 "$ROOT/packaging/icons/kerminal-256.png" \
        "$STAGE/share/icons/hicolor/256x256/apps/com.klpod221.Kerminal.png"
    install -Dm644 "$ROOT/packaging/icons/kerminal-512.png" \
        "$STAGE/share/icons/hicolor/512x512/apps/com.klpod221.Kerminal.png"

    tar -czf "$DIST/$ARCHIVE_BASE.tar.gz" -C "$STAGE" .
}

package_macos() {
    local app="$STAGE/Kerminal.app"
    local iconset="$STAGE/Kerminal.iconset"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset"

    install -m755 "$BIN_DIR/kerminal" "$app/Contents/MacOS/kerminal"

    for size in 16 32 64 128 256 512; do
        sips -z "$size" "$size" "$ROOT/app-icon.png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
        sips -z $((size * 2)) $((size * 2)) "$ROOT/app-icon.png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/Kerminal.icns"
    rm -rf "$iconset"

    cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Kerminal</string>
    <key>CFBundleDisplayName</key><string>Kerminal</string>
    <key>CFBundleIdentifier</key><string>com.klpod221.Kerminal</string>
    <key>CFBundleExecutable</key><string>kerminal</string>
    <key>CFBundleIconFile</key><string>Kerminal</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
</dict>
</plist>
EOF

    ditto -c -k --keepParent "$app" "$DIST/$ARCHIVE_BASE.zip"
}

package_windows() {
    install -m755 "$BIN_DIR/kerminal.exe" "$STAGE/kerminal.exe"
    install -m644 "$ROOT/LICENSE" "$STAGE/LICENSE"

    local win_stage win_out
    win_stage="$(cygpath -w "$STAGE")"
    win_out="$(cygpath -w "$DIST/$ARCHIVE_BASE.zip")"
    powershell -NoProfile -Command "Compress-Archive -Path '$win_stage\\*' -DestinationPath '$win_out' -Force"
}

case "$PLATFORM" in
    linux) package_linux ;;
    macos) package_macos ;;
    windows) package_windows ;;
    *)
        echo "Unknown platform: $PLATFORM"
        exit 1
        ;;
esac

rm -rf "$STAGE"
echo "Packaged: $(ls "$DIST"/"$ARCHIVE_BASE".*)"

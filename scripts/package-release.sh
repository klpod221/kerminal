#!/usr/bin/env bash
# ------------------------------------------
# Package a built `kerminal` release binary into native installers and archives.
# Usage: scripts/package-release.sh <linux|macos|windows> <target-triple> <asset-suffix> <version>
# Example: scripts/package-release.sh linux x86_64-unknown-linux-gnu linux-x86_64 3.0.0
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
trap 'rm -rf "$STAGE"' EXIT

package_linux() {
    local deb_arch rpm_arch
    case "$SUFFIX" in
        *aarch64*|*arm64*)
            deb_arch="arm64"
            rpm_arch="aarch64"
            ;;
        *)
            deb_arch="amd64"
            rpm_arch="x86_64"
            ;;
    esac

    # 1. Portable tarball (also used by AUR kerminal-bin and Flatpak CI)
    local tar_stage="$STAGE/tar"
    mkdir -p "$tar_stage"
    install -Dm755 "$BIN_DIR/kerminal" "$tar_stage/kerminal"
    strip "$tar_stage/kerminal" || true
    if [[ -f "$BIN_DIR/kerminal-mcp" ]]; then
        install -Dm755 "$BIN_DIR/kerminal-mcp" "$tar_stage/kerminal-mcp"
        strip "$tar_stage/kerminal-mcp" || true
    fi

    install -Dm644 "$ROOT/packaging/linux/com.klpod221.Kerminal.desktop" \
        "$tar_stage/share/applications/com.klpod221.Kerminal.desktop"
    install -Dm644 "$ROOT/packaging/linux/com.klpod221.Kerminal.metainfo.xml" \
        "$tar_stage/share/metainfo/com.klpod221.Kerminal.metainfo.xml"
    sed -i "s/@VERSION@/$VERSION/g; s/@DATE@/$RELEASE_DATE/g" \
        "$tar_stage/share/metainfo/com.klpod221.Kerminal.metainfo.xml"

    install -Dm644 "$ROOT/packaging/icons/kerminal-256.png" \
        "$tar_stage/share/icons/hicolor/256x256/apps/com.klpod221.Kerminal.png"
    install -Dm644 "$ROOT/packaging/icons/kerminal-512.png" \
        "$tar_stage/share/icons/hicolor/512x512/apps/com.klpod221.Kerminal.png"

    tar -czf "$DIST/$ARCHIVE_BASE.tar.gz" -C "$tar_stage" .

    # 2. Debian (.deb)
    if command -v dpkg-deb >/dev/null 2>&1; then
        local deb_dir="$STAGE/deb"
        mkdir -p "$deb_dir/DEBIAN" "$deb_dir/usr/bin" "$deb_dir/usr/share/doc/kerminal"
        install -Dm755 "$tar_stage/kerminal" "$deb_dir/usr/bin/kerminal"
        if [[ -f "$tar_stage/kerminal-mcp" ]]; then
            install -Dm755 "$tar_stage/kerminal-mcp" "$deb_dir/usr/bin/kerminal-mcp"
        fi
        cp -r "$tar_stage/share/." "$deb_dir/usr/share/"
        install -Dm644 "$ROOT/LICENSE" "$deb_dir/usr/share/doc/kerminal/copyright"

        cat > "$deb_dir/DEBIAN/control" <<EOF
Package: kerminal
Version: $VERSION
Section: utils
Priority: optional
Architecture: $deb_arch
Maintainer: klpod221 <klpod221@gmail.com>
Depends: libc6, libgcc-s1, libssl3 | libssl1.1, libfontconfig1, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0
Homepage: https://github.com/klpod221/kerminal
Description: GPU-accelerated terminal emulator and SSH manager with multi-device sync
EOF
        dpkg-deb --build --root-owner-group "$deb_dir" "$DIST/Kerminal_${VERSION}_${deb_arch}.deb"
    fi

    # 3. RPM (.rpm)
    if command -v rpmbuild >/dev/null 2>&1; then
        local rpm_top="$STAGE/rpmbuild"
        mkdir -p "$rpm_top"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
        local rpm_mcp_install=""
        local rpm_mcp_file=""
        if [[ -f "$tar_stage/kerminal-mcp" ]]; then
            rpm_mcp_install="install -Dm755 \"$tar_stage/kerminal-mcp\" %{buildroot}/usr/bin/kerminal-mcp"
            rpm_mcp_file="/usr/bin/kerminal-mcp"
        fi
        cat > "$rpm_top/SPECS/kerminal.spec" <<EOF
Name:           Kerminal
Version:        $VERSION
Release:        1
Summary:        GPU-accelerated terminal emulator and SSH manager
License:        GPL-3.0-or-later
URL:            https://github.com/klpod221/kerminal
Requires:       openssl-libs, fontconfig, libxcb, libxkbcommon, libxkbcommon-x11, wayland-client

%define _binary_payload w2.xzdio

%description
GPU-accelerated terminal emulator and SSH manager with multi-device sync.

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share %{buildroot}/usr/share/licenses/kerminal
install -Dm755 "$tar_stage/kerminal" %{buildroot}/usr/bin/kerminal
$rpm_mcp_install
cp -r "$tar_stage/share/." %{buildroot}/usr/share/
install -Dm644 "$ROOT/LICENSE" %{buildroot}/usr/share/licenses/kerminal/LICENSE

%files
/usr/bin/kerminal
$rpm_mcp_file
/usr/share/applications/com.klpod221.Kerminal.desktop
/usr/share/metainfo/com.klpod221.Kerminal.metainfo.xml
/usr/share/icons/hicolor/256x256/apps/com.klpod221.Kerminal.png
/usr/share/icons/hicolor/512x512/apps/com.klpod221.Kerminal.png
/usr/share/licenses/kerminal/LICENSE
EOF
        rpmbuild --define "_topdir $rpm_top" --target "$rpm_arch" -bb "$rpm_top/SPECS/kerminal.spec"
        find "$rpm_top/RPMS" -name "*.rpm" -exec cp {} "$DIST/" \;
    fi

    # 4. AppImage (.AppImage)
    if [[ "${SKIP_APPIMAGE:-0}" != "1" ]]; then
        local appdir="$STAGE/Kerminal.AppDir"
        local tool="$STAGE/appimagetool"
        mkdir -p "$appdir/usr/bin" "$appdir/usr/share"
        install -Dm755 "$tar_stage/kerminal" "$appdir/usr/bin/kerminal"
        cp -r "$tar_stage/share/." "$appdir/usr/share/"
        cp "$tar_stage/share/applications/com.klpod221.Kerminal.desktop" "$appdir/com.klpod221.Kerminal.desktop"
        cp "$ROOT/packaging/icons/kerminal-256.png" "$appdir/com.klpod221.Kerminal.png"
        cp "$ROOT/packaging/icons/kerminal-256.png" "$appdir/.DirIcon"

        cat > "$appdir/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/kerminal" "$@"
EOF
        chmod +x "$appdir/AppRun"

        wget -q "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${rpm_arch}.AppImage" -O "$tool"
        chmod +x "$tool"
        ARCH="$rpm_arch" "$tool" --appimage-extract-and-run "$appdir" "$DIST/Kerminal_${VERSION}_${deb_arch}.AppImage"
    fi
}

package_macos() {
    local mac_arch
    case "$SUFFIX" in
        *aarch64*|*arm64*) mac_arch="aarch64" ;;
        *) mac_arch="x64" ;;
    esac

    local app="$STAGE/Kerminal.app"
    local iconset="$STAGE/Kerminal.iconset"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset"

    install -m755 "$BIN_DIR/kerminal" "$app/Contents/MacOS/kerminal"
    if [[ -f "$BIN_DIR/kerminal-mcp" ]]; then
        install -m755 "$BIN_DIR/kerminal-mcp" "$app/Contents/MacOS/kerminal-mcp"
    fi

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

    # 1. .app.tar.gz bundle
    tar -czf "$DIST/Kerminal_${VERSION}_${mac_arch}.app.tar.gz" -C "$STAGE" Kerminal.app

    # 2. .dmg disk image with /Applications symlink
    local dmg_stage="$STAGE/dmg"
    mkdir -p "$dmg_stage"
    cp -R "$app" "$dmg_stage/Kerminal.app"
    ln -s /Applications "$dmg_stage/Applications"
    hdiutil create -volname "Kerminal" -srcfolder "$dmg_stage" -ov -format UDZO \
        "$DIST/Kerminal_${VERSION}_${mac_arch}.dmg"
}

package_windows() {
    local win_stage win_zip_out win_dist win_root ico_win exe_win lic_win conpty_win openconsole_win
    mkdir -p "$STAGE/zip" "$STAGE/conpty"
    install -m755 "$BIN_DIR/kerminal.exe" "$STAGE/zip/kerminal.exe"
    if [[ -f "$BIN_DIR/kerminal-mcp.exe" ]]; then
        install -m755 "$BIN_DIR/kerminal-mcp.exe" "$STAGE/zip/kerminal-mcp.exe"
    fi
    install -m644 "$ROOT/LICENSE" "$STAGE/zip/LICENSE"

    # Bundle modern Microsoft ConPTY (conpty.dll + OpenConsole.exe) so portable-pty sideloads
    # it instead of falling back to Windows' legacy inbox conhost.exe.
    local conpty_ver="1.25.261109001"
    local conpty_nupkg="$STAGE/conpty.zip"
    curl -fsSL "https://api.nuget.org/v3-flatcontainer/microsoft.windows.console.conpty/${conpty_ver}/microsoft.windows.console.conpty.${conpty_ver}.nupkg" -o "$conpty_nupkg"
    powershell -NoProfile -Command "Expand-Archive -Path '$(cygpath -w "$conpty_nupkg")' -DestinationPath '$(cygpath -w "$STAGE/conpty")' -Force"
    install -m755 "$STAGE/conpty/runtimes/win-x64/native/conpty.dll" "$STAGE/zip/conpty.dll"
    install -m755 "$STAGE/conpty/build/native/runtimes/x64/OpenConsole.exe" "$STAGE/zip/OpenConsole.exe"

    win_stage="$(cygpath -w "$STAGE/zip")"
    win_zip_out="$(cygpath -w "$DIST/$ARCHIVE_BASE.zip")"
    powershell -NoProfile -Command "Compress-Archive -Path '$win_stage\\*' -DestinationPath '$win_zip_out' -Force"

    win_dist="$(cygpath -w "$DIST")"
    win_root="$(cygpath -w "$ROOT")"
    exe_win="$(cygpath -w "$BIN_DIR/kerminal.exe")"
    lic_win="$(cygpath -w "$ROOT/LICENSE")"
    ico_win="$(cygpath -w "$ROOT/packaging/icons/kerminal.ico")"
    conpty_win="$(cygpath -w "$STAGE/zip/conpty.dll")"
    openconsole_win="$(cygpath -w "$STAGE/zip/OpenConsole.exe")"

    # 2. NSIS installer (*_x64-setup.exe)
    if command -v makensis >/dev/null 2>&1; then
        cat > "$STAGE/kerminal.nsi" <<EOF
!include "MUI2.nsh"
Name "Kerminal"
OutFile "$win_dist\\Kerminal_${VERSION}_x64-setup.exe"
InstallDir "\$PROGRAMFILES64\\Kerminal"
InstallDirRegKey HKLM "Software\\Kerminal" "Install_Dir"
RequestExecutionLevel admin
Unicode True

!define MUI_ICON "$ico_win"
!define MUI_UNICON "$ico_win"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Kerminal"
  SetOutPath "\$INSTDIR"
  File "$exe_win"
  File "$lic_win"
  File "$conpty_win"
  File "$openconsole_win"
  CreateDirectory "\$SMPROGRAMS\\Kerminal"
  CreateShortCut "\$SMPROGRAMS\\Kerminal\\Kerminal.lnk" "\$INSTDIR\\kerminal.exe" "" "\$INSTDIR\\kerminal.exe" 0
  CreateShortCut "\$DESKTOP\\Kerminal.lnk" "\$INSTDIR\\kerminal.exe" "" "\$INSTDIR\\kerminal.exe" 0
  WriteRegStr HKLM "Software\\Kerminal" "Install_Dir" "\$INSTDIR"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Kerminal" "DisplayName" "Kerminal"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Kerminal" "DisplayVersion" "$VERSION"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Kerminal" "Publisher" "klpod221"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Kerminal" "UninstallString" '"\$INSTDIR\\uninstall.exe"'
  WriteUninstaller "\$INSTDIR\\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "\$INSTDIR\\kerminal.exe"
  Delete "\$INSTDIR\\LICENSE"
  Delete "\$INSTDIR\\conpty.dll"
  Delete "\$INSTDIR\\OpenConsole.exe"
  Delete "\$INSTDIR\\uninstall.exe"
  RMDir "\$INSTDIR"
  Delete "\$SMPROGRAMS\\Kerminal\\Kerminal.lnk"
  RMDir "\$SMPROGRAMS\\Kerminal"
  Delete "\$DESKTOP\\Kerminal.lnk"
  DeleteRegKey HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Kerminal"
  DeleteRegKey HKLM "Software\\Kerminal"
SectionEnd
EOF
        makensis "$(cygpath -w "$STAGE/kerminal.nsi")"
    fi

    # 3. WiX v5 MSI installer (*_x64_en-US.msi)
    if command -v wix >/dev/null 2>&1; then
        cat > "$STAGE/kerminal.wxs" <<EOF
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Package Name="Kerminal"
           Manufacturer="klpod221"
           Version="$VERSION"
           UpgradeCode="7B9E2A44-8E5A-4B43-9F77-1E3A9A4E2210"
           Scope="perMachine">
    <MajorUpgrade DowngradeErrorMessage="A newer version of Kerminal is already installed." />
    <MediaTemplate EmbedCab="yes" />
    <Icon Id="KerminalIcon" SourceFile="$ico_win" />
    <Property Id="ARPPRODUCTICON" Value="KerminalIcon" />

    <StandardDirectory Id="ProgramFiles64Folder">
      <Directory Id="INSTALLFOLDER" Name="Kerminal" />
    </StandardDirectory>
    <StandardDirectory Id="ProgramMenuFolder">
      <Directory Id="AppProgramsFolder" Name="Kerminal" />
    </StandardDirectory>

    <Feature Id="MainFeature" Title="Kerminal" Level="1">
      <Component Id="MainExe" Directory="INSTALLFOLDER" Guid="C81F2D09-63A1-44F2-B42F-2B8D3C9B4411">
        <File Id="KerminalExe" Source="$exe_win" KeyPath="yes">
          <Shortcut Id="StartMenuShortcut"
                    Directory="AppProgramsFolder"
                    Name="Kerminal"
                    Icon="KerminalIcon"
                    Advertise="yes" />
        </File>
        <File Id="LicenseFile" Source="$lic_win" />
        <File Id="ConptyDll" Source="$conpty_win" />
        <File Id="OpenConsoleExe" Source="$openconsole_win" />
      </Component>
      <Component Id="StartMenuCleanup" Directory="AppProgramsFolder" Guid="A93C1170-2D3F-4E91-8A4B-5C1E7F6B0022">
        <RemoveFolder Id="RemoveAppProgramsFolder" On="uninstall" />
        <RegistryValue Root="HKCU" Key="Software\\klpod221\\Kerminal" Name="installed" Type="integer" Value="1" KeyPath="yes" />
      </Component>
    </Feature>
  </Package>
</Wix>
EOF
        wix build -arch x64 -o "$win_dist\\Kerminal_${VERSION}_x64_en-US.msi" "$(cygpath -w "$STAGE/kerminal.wxs")"
    fi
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
echo "Packaged assets:"
ls -lh "$DIST"/

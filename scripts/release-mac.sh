#!/usr/bin/env bash
# Builds the macOS release: universal (Apple Silicon + Intel) VST3 and CLAP, with an
# installer, in dist/Duck-Surgeon-<version>-macOS.dmg.
#
# Needs both Rust targets: rustup target add aarch64-apple-darwin x86_64-apple-darwin
# The bundles are signed ad hoc (not notarised): see Install.command for what testers do.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
SHORT="${VERSION%%-*}"                     # 0.9.0-beta.1 -> 0.9.0 (Apple wants numbers)
NAME="Duck Surgeon"
ID="dev.kicksurgeon.ducksurgeon"
OUT="dist/Duck-Surgeon-$VERSION-macOS"
DMG="dist/Duck-Surgeon-$VERSION-macOS.dmg"
PLIST=/usr/libexec/PlistBuddy

echo "== Duck Surgeon $VERSION"
rm -rf "$OUT" "$DMG"
mkdir -p "$OUT"

# Our identity and version in a bundle's Info.plist (nih-plug writes generic ones), then sign.
brand() {
  local bundle="$1" id="$2"
  local info="$bundle/Contents/Info.plist"
  $PLIST -c "Set :CFBundleIdentifier $id" "$info"
  $PLIST -c "Set :CFBundleShortVersionString $SHORT" "$info"
  $PLIST -c "Set :CFBundleVersion $VERSION" "$info"
  $PLIST -c "Set :NSHumanReadableCopyright GPL-3.0-or-later, Duck Surgeon contributors" "$info"
  codesign --force --deep -s - "$bundle"
}

echo "== plug-ins (universal)"
cargo xtask bundle-universal duck_plugin --release
for ext in vst3 clap; do
  cp -R "target/bundled/$NAME.$ext" "$OUT/"
  brand "$OUT/$NAME.$ext" "$ID.$ext"
done

echo "== installer and docs"
cat > "$OUT/Install.command" <<'EOF'
#!/bin/bash
# Duck Surgeon installer: copies the plug-ins into your user plug-in folders and lifts
# macOS's download block (this build is not notarised by Apple).
set -e
cd "$(dirname "$0")"
VST3="$HOME/Library/Audio/Plug-Ins/VST3"
CLAP="$HOME/Library/Audio/Plug-Ins/CLAP"
mkdir -p "$VST3" "$CLAP"
for item in "Duck Surgeon.vst3:$VST3" "Duck Surgeon.clap:$CLAP"; do
  name="${item%%:*}"; dest="${item#*:}"
  rm -rf "$dest/$name"
  cp -R "$name" "$dest/"
  xattr -dr com.apple.quarantine "$dest/$name" 2>/dev/null || true
  echo "Installed $dest/$name"
done
echo
echo "Done. Rescan plug-ins in your DAW (Ableton Live: Settings > Plug-Ins > Use VST3"
echo "Plug-In System Folders, then Rescan)."
EOF
chmod +x "$OUT/Install.command"

cat > "$OUT/READ ME.txt" <<EOF
Duck Surgeon $VERSION for macOS 11 or later, Apple Silicon and Intel.

INSTALL
1. Double-click "Install.command". macOS blocks it, because this build is not notarised by
   Apple. Close the message, then:
   - macOS 15 or later: System Settings > Privacy & Security > Open Anyway.
   - macOS 11 to 14: right-click "Install.command", choose Open, then Open again.
   It copies the VST3 and CLAP into your user plug-in folders and unblocks them. Copying them
   by hand leaves them blocked.
2. Rescan plug-ins in your DAW. Duck Surgeon is an effect: put it on your bass.

Licence: GPL-3.0-or-later (LICENSE).
EOF
cp LICENSE "$OUT/LICENSE.txt"

echo "== disk image"
# hdiutil now and then fails with "Resource busy" on CI machines: try again.
for try in 1 2 3; do
  hdiutil create -quiet -ov -volname "$NAME $VERSION" -srcfolder "$OUT" \
    -fs HFS+ -format UDZO "$DMG" && break
  [ "$try" = 3 ] && { echo "hdiutil failed" >&2; exit 1; }
  sleep 5
done
hdiutil verify -quiet "$DMG"
(cd dist && shasum -a 256 "$(basename "$DMG")") | tee "$DMG.sha256"
for f in "$OUT/$NAME.vst3/Contents/MacOS/$NAME" "$OUT/$NAME.clap/Contents/MacOS/$NAME"; do
  lipo -info "$f"
done
du -h "$DMG"

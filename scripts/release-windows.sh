#!/usr/bin/env bash
# Builds the Windows release (x64): VST3 and CLAP, packed as an installer
# (dist/Duck-Surgeon-<version>-Windows-Setup.exe) and a zip for installing by hand.
#
# Runs in Git Bash on Windows. Needs Inno Setup 6 (ISCC.exe); CI installs it with Chocolatey.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
SHORT="${VERSION%%-*}"                     # 0.9.0-beta.1 -> 0.9.0
NAME="Duck Surgeon"
STAGE="dist/stage-windows"
ZIP="dist/Duck-Surgeon-$VERSION-Windows.zip"
SETUP="dist/Duck-Surgeon-$VERSION-Windows-Setup.exe"

ISCC="${ISCC:-}"
if [ -z "$ISCC" ]; then
  for c in "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" "/c/Program Files/Inno Setup 6/ISCC.exe"; do
    [ -f "$c" ] && ISCC="$c" && break
  done
fi
command -v "$ISCC" >/dev/null 2>&1 || [ -f "$ISCC" ] || {
  echo "Inno Setup 6 (ISCC.exe) not found: install it or set ISCC" >&2
  exit 1
}

echo "== Duck Surgeon $VERSION"
rm -rf "$STAGE" "$ZIP" "$SETUP"
mkdir -p "$STAGE"

echo "== plug-ins"
cargo xtask bundle duck_plugin --release
cp -R "target/bundled/$NAME.vst3" "$STAGE/"
cp "target/bundled/$NAME.clap" "$STAGE/"

cat > "$STAGE/READ ME.txt" <<EOF
Duck Surgeon $VERSION for Windows 10 or later, 64-bit.

INSTALL
Run Duck-Surgeon-$VERSION-Windows-Setup.exe. It puts the VST3 in
C:\Program Files\Common Files\VST3 and the CLAP in C:\Program Files\Common Files\CLAP.
Windows SmartScreen may warn because the installer is not signed: More info, then Run anyway.

Or by hand, from the zip: copy "Duck Surgeon.vst3" (a folder) and "Duck Surgeon.clap" into
those two folders. Then rescan plug-ins in your DAW. Duck Surgeon is an effect: put it on
your bass.

Licence: GPL-3.0-or-later (LICENSE).
EOF
cp LICENSE "$STAGE/LICENSE.txt"

echo "== installer"
# MSYS would rewrite /D... arguments as paths: turn that off for this call.
MSYS2_ARG_CONV_EXCL='*' "$ISCC" /Q \
  "/DAppVersion=$VERSION" "/DNumericVersion=$SHORT.0" \
  "/DStage=$(cygpath -w "$PWD/$STAGE")" "/DOutDir=$(cygpath -w "$PWD/dist")" \
  "$(cygpath -w "$PWD/installer/windows/duck-surgeon.iss")"
test -f "$SETUP"

echo "== zip"
powershell -NoProfile -Command \
  "Compress-Archive -Path '$(cygpath -w "$PWD/$STAGE")\\*' -DestinationPath '$(cygpath -w "$PWD/$ZIP")'"

for f in "$SETUP" "$ZIP"; do
  (cd dist && sha256sum "$(basename "$f")") | tee "$f.sha256"
done
du -h "$SETUP" "$ZIP"

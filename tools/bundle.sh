#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
name="NTE Mac"
id="io.github.nanhudev.nte-mac"
case "${1:-}" in
    --inspect-only)
        name="NTE Mac 只读诊断"
        id="$id.inspect"
        cargo build --locked --release --features inspect-only --target-dir target/inspect
        exe="target/inspect/release/nte-mac"
        ;;
    "")
        cargo build --locked --release
        exe="target/release/nte-mac"
        ;;
    *) echo 'Usage: bash tools/bundle.sh [--inspect-only]' >&2; exit 2 ;;
esac
dest="$PWD/target/$name.app"
stage=$(mktemp -d "$PWD/target/.bundle.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/$name.app"
mkdir -p "$app/Contents/MacOS"
cp "$exe" "$app/Contents/MacOS/nte-mac"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$id</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundleExecutable</key><string>nte-mac</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>2</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign "${NTE_SIGN_IDENTITY:--}" "$app"
codesign --verify --strict "$app"
if [[ -e "$dest" ]]; then
    if diff -qr "$dest" "$app" >/dev/null; then
        echo "Unchanged: $dest"
        exit 0
    fi
    dest="$PWD/target/candidates/$(date +%Y%m%d-%H%M%S)-$$/$name.app"
    mkdir -p "$(dirname "$dest")"
    echo "Existing app preserved. A different signature may require new permissions." >&2
fi
mv "$app" "$dest"
echo "$dest"

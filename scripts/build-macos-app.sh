#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
[ "$(uname -s)" = "Darwin" ] || { printf '%s\n' 'This bundle script requires macOS.' >&2; exit 1; }
profile=debug
case "${1-}" in
    "") ;;
    --release) profile=release ;;
    *) printf '%s\n' 'Usage: build-macos-app.sh [--release]' >&2; exit 2 ;;
esac
app_id=$(awk -F '"' '/^pub const APP_ID: / { print $2; exit }' src/lib.rs)
version=$(awk -F '"' '/^version = / { print $2; exit }' Cargo.toml)
build_number=${BUILD_NUMBER:-1}
case "$build_number" in
    ''|*[!0-9]*) printf '%s\n' 'BUILD_NUMBER must be a positive integer.' >&2; exit 2 ;;
esac
[ "$build_number" -gt 0 ] || { printf '%s\n' 'BUILD_NUMBER must be a positive integer.' >&2; exit 2; }
[ -n "$app_id" ] && [ -n "$version" ]
if [ "$profile" = release ]; then
    cargo build --locked --release --bin langgraph-builder
else
    cargo build --locked --bin langgraph-builder
fi
target_dir=${CARGO_TARGET_DIR:-target}
if [ -n "${CARGO_BUILD_TARGET:-}" ]; then
    target_dir="$target_dir/$CARGO_BUILD_TARGET"
fi
app="dist/LangGraph Builder.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$target_dir/$profile/langgraph-builder" "$app/Contents/MacOS/LangGraph Builder"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDisplayName</key><string>LangGraph Builder</string>
  <key>CFBundleName</key><string>LangGraph Builder</string>
  <key>CFBundleExecutable</key><string>LangGraph Builder</string>
  <key>CFBundleIdentifier</key><string>$app_id</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$build_number</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
if [ -f assets/AppIcon.icns ]; then
    install -m 644 assets/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
fi
plutil -lint "$app/Contents/Info.plist"
if [ -n "${SIGN_IDENTITY:-}" ]; then
    codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$app"
else
    codesign --force --sign - "$app"
fi
codesign --verify --strict "$app"
printf '%s\n' "$(pwd)/$app"

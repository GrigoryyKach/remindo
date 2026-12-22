#!/bin/bash
set -eu
cd "$(dirname "$0")"
if [ "$(uname -s)-$(uname -m)" != "Darwin-arm64" ]; then
  echo "package-macos.sh needs macOS on Apple Silicon (arm64)" >&2
  exit 1
fi
version=$(grep -m1 -E '^version\s*=' Cargo.toml | sed -E 's/.*"(.+)".*/\1/')
cargo build --release --locked
project="$PWD"
cd "${CARGO_TARGET_DIR:-target}/release"
app="Remindo.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" Remindo.iconset
cp Remindo "$app/Contents/MacOS/"
for n in 16 32 128 256 512; do
  sips -z "$n" "$n" "$project/assets/icon.png" --out "Remindo.iconset/icon_${n}x${n}.png" >/dev/null
  if [ "$n" -lt 512 ]; then sips -z "$((2*n))" "$((2*n))" "$project/assets/icon.png" --out "Remindo.iconset/icon_${n}x${n}@2x.png" >/dev/null; fi
done
iconutil -c icns Remindo.iconset -o "$app/Contents/Resources/Remindo.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>Remindo</string>
<key>CFBundleIdentifier</key><string>local.remindo</string>
<key>CFBundleName</key><string>Remindo</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleIconFile</key><string>Remindo.icns</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$app"
codesign --verify --strict "$app"
COPYFILE_DISABLE=1 tar -czf Remindo-macos-arm64.tar.gz "$app"

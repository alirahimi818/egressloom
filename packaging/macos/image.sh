#!/bin/sh
set -eu
root=$1
version=$2
image=$3
app="$image/EgressLoom.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS"
mv "$root/share/egressloom" "$contents/Resources"
mv "$root/share/doc/egressloom" "$contents/Resources/docs"
cp packaging/macos/EgressLoom.icns "$contents/Resources/"
cp "$root/bin/egressloom" "$contents/MacOS/egressloom-cli"
clang -arch arm64 -arch x86_64 -mmacosx-version-min=11.0 -framework AppKit \
    packaging/macos/main.m -o "$contents/MacOS/EgressLoom"
cat > "$contents/Info.plist" <<PLIST
<plist version="1.0"><dict>
<key>CFBundleName</key><string>EgressLoom</string>
<key>CFBundleIdentifier</key><string>com.github.alirahimi818.egressloom</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleExecutable</key><string>EgressLoom</string>
<key>CFBundleIconFile</key><string>EgressLoom.icns</string>
<key>CFBundleShortVersionString</key><string>${version%%-*}</string>
<key>CFBundleVersion</key><string>${version%%-*}</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$contents/MacOS/egressloom-cli"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
# Source installations use the same bundle without mounting a disk image.
if [ "$#" -eq 3 ]; then exit 0; fi
ln -s /Applications "$image/Applications"
hdiutil create -quiet -volname EgressLoom -srcfolder "$image" -format UDZO "$4"
hdiutil verify "$4"

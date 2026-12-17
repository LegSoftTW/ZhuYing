#!/bin/zsh
# 建置 Release 版並安裝到 ~/Library/Input Methods，然後向系統註冊、啟用。
set -euo pipefail

ROOT=${0:A:h:h}
DEST="$HOME/Library/Input Methods"
BUILD="$ROOT/build"

cd "$ROOT"
xcodegen generate --quiet
xcodebuild -project MacType.xcodeproj -scheme MacType -configuration Release -destination 'generic/platform=macOS' \
  -derivedDataPath "$BUILD" build -quiet

pkill -x MacType || true
mkdir -p "$DEST"
rm -rf "$DEST/MacType.app"
cp -R "$BUILD/Build/Products/Release/MacType.app" "$DEST/"
"$DEST/MacType.app/Contents/MacOS/MacType" install
open "$DEST/MacType.app"
echo "已安裝：$DEST/MacType.app"

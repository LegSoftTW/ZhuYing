#!/bin/zsh
# 從原始碼建置 Release 版並安裝到 ~/Library/Input Methods，然後向系統註冊、啟用。
set -euo pipefail

ROOT=${0:A:h:h}
DEST="$HOME/Library/Input Methods"
BUILD="$ROOT/build"

cd "$ROOT"
command -v xcodegen >/dev/null || { echo "需要 XcodeGen：brew install xcodegen" >&2; exit 1; }
if [[ -e "/Library/Input Methods/ZhuYing.app" ]]; then
  echo "已經用安裝檔裝過注英，請先移除：sudo rm -rf '/Library/Input Methods/ZhuYing.app'" >&2
  exit 1
fi

read VERSION BUILD_NUMBER < <("$ROOT/scripts/version.sh")
xcodegen generate --quiet
xcodebuild -project ZhuYing.xcodeproj -scheme ZhuYing -configuration Release -destination 'generic/platform=macOS' \
  -derivedDataPath "$BUILD" MARKETING_VERSION="$VERSION" CURRENT_PROJECT_VERSION="$BUILD_NUMBER" build -quiet

pkill -x ZhuYing || true
mkdir -p "$DEST"
rm -rf "$DEST/ZhuYing.app"
cp -R "$BUILD/Build/Products/Release/ZhuYing.app" "$DEST/"
"$DEST/ZhuYing.app/Contents/MacOS/ZhuYing" install
open "$DEST/ZhuYing.app"
echo "已安裝：$DEST/ZhuYing.app"

#!/bin/zsh
# 建置 Release 版並打包成安裝檔 build/ZhuYing-<版本>.pkg，安裝到 /Library/Input Methods。
#
# 簽章與公證會自動判斷：
# - 鑰匙圈裡有 Developer ID Application 憑證：用它簽 App（否則 ad-hoc 簽章）
# - 有 Developer ID Installer 憑證：用它簽安裝檔
# - 設了 NOTARY_KEY_PATH、NOTARY_KEY_ID、NOTARY_ISSUER_ID：送 Apple 公證並釘上公證票
set -euo pipefail

ROOT=${0:A:h:h}
VERSION=${1:-$(git -C "$ROOT" describe --tags --abbrev=0 2>/dev/null | sed 's/^v//' || true)}
VERSION=${VERSION:-0.0.0}
BUILD_NUMBER=${BUILD_NUMBER:-$(git -C "$ROOT" rev-list --count HEAD)}
BUILD="$ROOT/build"
OUT="$BUILD/ZhuYing-$VERSION.pkg"

identity() {
  security find-identity -v -p "$1" 2>/dev/null | grep -o "\"$2: [^\"]*\"" | head -1 | tr -d '"' || true
}
APP_IDENTITY=$(identity codesigning "Developer ID Application")
PKG_IDENTITY=$(identity basic "Developer ID Installer")

cd "$ROOT"
command -v xcodegen >/dev/null || { echo "需要 XcodeGen：brew install xcodegen" >&2; exit 1; }
xcodegen generate --quiet

signing=()
if [[ -n $APP_IDENTITY ]]; then
  team=${APP_IDENTITY##*\(}; team=${team%\)}
  signing=(CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY="$APP_IDENTITY" DEVELOPMENT_TEAM="$team" OTHER_CODE_SIGN_FLAGS=--timestamp)
  echo "App 簽章：$APP_IDENTITY"
else
  echo "App 簽章：ad-hoc"
fi

rm -rf "$BUILD/Build/Products/Release/ZhuYing.app"
xcodebuild -project ZhuYing.xcodeproj -scheme ZhuYing -configuration Release -destination 'generic/platform=macOS' \
  -derivedDataPath "$BUILD" MARKETING_VERSION="$VERSION" CURRENT_PROJECT_VERSION="$BUILD_NUMBER" "${signing[@]}" build -quiet
APP="$BUILD/Build/Products/Release/ZhuYing.app"
codesign --verify --deep --strict "$APP"

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/root"
cp -R "$APP" "$STAGE/root/"
pkgbuild --analyze --root "$STAGE/root" "$STAGE/component.plist" >/dev/null
plutil -replace 0.BundleIsRelocatable -bool NO "$STAGE/component.plist"
pkgbuild --root "$STAGE/root" --component-plist "$STAGE/component.plist" \
  --install-location "/Library/Input Methods" --scripts "$ROOT/scripts/pkg" \
  --identifier com.legsoft.inputmethod.ZhuYing.pkg --version "$VERSION" "$STAGE/ZhuYing.pkg" >/dev/null

cat >"$STAGE/distribution.xml" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
    <title>注英</title>
    <options customize="never" require-scripts="false" hostArchitectures="arm64,x86_64"/>
    <domains enable_anywhere="false" enable_currentUserHome="false" enable_localSystem="true"/>
    <volume-check><allowed-os-versions><os-version min="14.0"/></allowed-os-versions></volume-check>
    <choices-outline><line choice="default"><line choice="app"/></line></choices-outline>
    <choice id="default"/>
    <choice id="app" visible="false"><pkg-ref id="com.legsoft.inputmethod.ZhuYing.pkg"/></choice>
    <pkg-ref id="com.legsoft.inputmethod.ZhuYing.pkg" version="$VERSION" onConclusion="none">ZhuYing.pkg</pkg-ref>
</installer-gui-script>
EOF

pkg_signing=()
if [[ -n $PKG_IDENTITY ]]; then
  pkg_signing=(--sign "$PKG_IDENTITY" --timestamp)
  echo "安裝檔簽章：$PKG_IDENTITY"
else
  echo "安裝檔簽章：無"
fi
rm -f "$OUT"
productbuild --distribution "$STAGE/distribution.xml" --package-path "$STAGE" "${pkg_signing[@]}" "$OUT" >/dev/null

if [[ -n ${NOTARY_KEY_PATH:-} && -n ${NOTARY_KEY_ID:-} && -n ${NOTARY_ISSUER_ID:-} ]]; then
  [[ -n $APP_IDENTITY && -n $PKG_IDENTITY ]] || { echo "公證需要 Developer ID Application 與 Installer 憑證" >&2; exit 1; }
  xcrun notarytool submit "$OUT" --key "$NOTARY_KEY_PATH" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER_ID" --wait
  xcrun stapler staple "$OUT"
  echo "已公證"
fi

echo "$OUT"

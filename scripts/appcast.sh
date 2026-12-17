#!/bin/zsh
# 用 Sparkle 的 EdDSA 金鑰簽安裝檔，產生並簽署自動更新用的 build/appcast.xml。
# 用法：appcast.sh <安裝檔> <下載網址的目錄>
# 金鑰：有 SPARKLE_KEY_FILE 就用它（CI），否則讀鑰匙圈裡帳號 ZhuYing 的金鑰。
set -euo pipefail

ROOT=${0:A:h:h}
PKG=$1
DOWNLOAD_BASE=$2
read VERSION BUILD_NUMBER < <("$ROOT/scripts/version.sh")

SPARKLE_VERSION=$(sed -n 's/^ *exactVersion: *//p' "$ROOT/project.yml")
SPARKLE_SHA256=34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e
TOOLS="$ROOT/build/sparkle-$SPARKLE_VERSION"
if [[ ! -x "$TOOLS/bin/sign_update" ]]; then
  mkdir -p "$TOOLS"
  curl -sSLo "$TOOLS.tar.xz" "https://github.com/sparkle-project/Sparkle/releases/download/$SPARKLE_VERSION/Sparkle-$SPARKLE_VERSION.tar.xz"
  echo "$SPARKLE_SHA256  $TOOLS.tar.xz" | shasum -a 256 -c - >/dev/null
  tar -xf "$TOOLS.tar.xz" -C "$TOOLS" bin/sign_update
  rm "$TOOLS.tar.xz"
fi

if [[ -n ${SPARKLE_KEY_FILE:-} ]]; then
  key=(--ed-key-file "$SPARKLE_KEY_FILE")
else
  key=(--account ZhuYing)
fi
signature=$("$TOOLS/bin/sign_update" "${key[@]}" "$PKG")

cat >"$ROOT/build/appcast.xml" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>注英</title>
    <item>
      <title>$VERSION</title>
      <pubDate>$(LC_ALL=C date -u "+%a, %d %b %Y %H:%M:%S +0000")</pubDate>
      <sparkle:version>$BUILD_NUMBER</sparkle:version>
      <sparkle:shortVersionString>$VERSION</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>14.0</sparkle:minimumSystemVersion>
      <enclosure url="$DOWNLOAD_BASE/${PKG:t}" sparkle:installationType="package" $signature type="application/octet-stream"/>
    </item>
  </channel>
</rss>
EOF
"$TOOLS/bin/sign_update" "${key[@]}" --disable-signing-warning "$ROOT/build/appcast.xml"
echo "$ROOT/build/appcast.xml"

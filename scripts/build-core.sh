#!/bin/zsh
# 建置 Rust 判斷核心（libzhuying.a，含 $ARCHS 指定的架構）與詞庫檔 zhuying.dat。
# 用法：build-core.sh <放 libzhuying.a 的目錄> <放 zhuying.dat 的目錄>；由 Xcode 的建置階段呼叫。
set -euo pipefail

ROOT=${0:A:h:h}
LIB_DIR=$1
DATA_DIR=$2
# Xcode 的建置階段不帶使用者的 PATH
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/usr/local/opt/rustup/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
command -v rustup >/dev/null || { echo "error: 需要 rustup：brew install rustup" >&2; exit 1; }

cd "$ROOT"
libs=()
for arch in ${=ARCHS:-$(uname -m)}; do
  target=${arch/arm64/aarch64}-apple-darwin
  rustup target add "$target" 2>/dev/null
  cargo build --quiet --release -p zhuying-ffi --target "$target"
  libs+=("target/$target/release/libzhuying.a")
done
mkdir -p "$LIB_DIR" "$DATA_DIR"
lipo -create $libs -output "$LIB_DIR/libzhuying.a"

# 詞庫編譯器要在這台機器上跑，不能沿用 Xcode 給目標 app 的環境
env -u SDKROOT -u MACOSX_DEPLOYMENT_TARGET cargo run --quiet --release -p zhuying-core --bin datagen -- \
  data/lexicon.txt data/bigrams.txt data/english.txt "$DATA_DIR/zhuying.dat"

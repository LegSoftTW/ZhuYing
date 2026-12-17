#!/bin/zsh
# Regenerates Packages/MacTypeCore/Sources/MacTypeCore/Resources/{lexicon,english}.txt
set -euo pipefail

MCBOPOMOFO_COMMIT=77dd797f7b33fcc4ec5e2c0b007f1d200f5d51ba
ROOT=${0:A:h:h}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

git -C "$WORK" init -q mcb
git -C "$WORK/mcb" fetch -q --depth 1 https://github.com/openvanilla/McBopomofo.git "$MCBOPOMOFO_COMMIT"
git -C "$WORK/mcb" checkout -q FETCH_HEAD

python3 -m venv "$WORK/venv"
"$WORK/venv/bin/pip" install -q wordfreq
"$WORK/venv/bin/python" -I "$ROOT/scripts/build-data.py" \
  "$WORK/mcb/Source/Data" "$ROOT/Packages/MacTypeCore/Sources/MacTypeCore/Resources"

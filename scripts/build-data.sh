#!/bin/zsh
# Regenerates data/{lexicon,bigrams,english}.txt
set -euo pipefail

MCBOPOMOFO_COMMIT=77dd797f7b33fcc4ec5e2c0b007f1d200f5d51ba
ROOT=${0:A:h:h}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

git -C "$WORK" init -q mcb
git -C "$WORK/mcb" fetch -q --depth 1 https://github.com/openvanilla/McBopomofo.git "$MCBOPOMOFO_COMMIT"
git -C "$WORK/mcb" checkout -q FETCH_HEAD

python3 -m venv "$WORK/venv"
"$WORK/venv/bin/pip" install -q wordfreq duckdb zstandard opencc-python-reimplemented
mkdir "$WORK/base"
"$WORK/venv/bin/python" -I "$ROOT/scripts/build-data.py" \
  "$WORK/mcb/Source/Data" "$WORK/base"
cp "$WORK/base/english.txt" "$ROOT/data/"
"$WORK/venv/bin/python" -I "$ROOT/scripts/build-context.py" \
  "$WORK/base/lexicon.txt" "$ROOT/data/extra-words.txt" "$WORK/corpus" "$ROOT/data"

#!/bin/zsh
# 印出「版本號 建置號」：版本號 = project.yml 的 MARKETING_VERSION（主.次）＋ 提交數，建置號 = 提交數。
set -euo pipefail
ROOT=${0:A:h:h}
base=$(sed -n 's/^ *MARKETING_VERSION: *"\{0,1\}\([0-9.]*\)"\{0,1\}$/\1/p' "$ROOT/project.yml")
count=$(git -C "$ROOT" rev-list --count HEAD)
echo "$base.$count $count"

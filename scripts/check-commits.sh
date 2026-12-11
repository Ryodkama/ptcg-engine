#!/usr/bin/env bash
# PR に含まれるコミットの件名が、決まりの形で (#Issue 番号) で終わるかを確かめる。
# 手元のフックは --no-verify で飛ばせるので、CI でも確かめる。
# 使い方: scripts/check-commits.sh <基準のコミット> <先頭のコミット>
set -euo pipefail

base="$1"
head="$2"
pattern='^(feat|fix|perf|refactor|docs|test|build|ci|chore|style|revert)(\([a-z0-9-]+\))?!?: .+ \(#[0-9]+\)$'
status=0

while IFS= read -r line; do
  sha="${line%% *}"
  subject="${line#* }"
  if ! printf '%s' "$subject" | grep -Eq "$pattern"; then
    echo "::error::${sha:0:7} の件名が決まりの形ではありません: $subject"
    status=1
  fi
done < <(git log --no-merges --format='%H %s' "$base..$head")

exit "$status"

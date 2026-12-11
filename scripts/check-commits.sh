#!/usr/bin/env bash
# PR に含まれるコミットの件名が、決まりの形で (#Issue 番号) で終わるかを確かめる。
# 手元のフックは --no-verify で飛ばせるので、CI でも確かめる。
# 使い方: scripts/check-commits.sh <基準のコミット> <先頭のコミット>
set -euo pipefail

# shellcheck source=commit-subject.sh
. "$(dirname "$0")/commit-subject.sh"

base="$1"
head="$2"

# この決まりより前に共有したコミットには番号が無い。履歴は書き換えないので対象から外す。
before_rule=43dc223d06ba70d57097f19622ae2cff41ea28e1

log=$(git log --no-merges --format='%h %s' "$base..$head" "^$before_rule")
status=0
while IFS= read -r line; do
  [ -n "$line" ] || continue
  subject="${line#* }"
  subject_is_generated "$subject" && continue
  if ! printf '%s' "$subject" | grep -Eq "$SUBJECT_FORM$SUBJECT_ISSUE"; then
    echo "::error::${line%% *} の件名が決まりの形ではありません: $subject"
    status=1
  fi
done <<< "$log"

exit "$status"

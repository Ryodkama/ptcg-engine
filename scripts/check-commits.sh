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
# テストでは環境変数で差し替える。
before_rule="${CHECK_COMMITS_BEFORE_RULE:-43dc223d06ba70d57097f19622ae2cff41ea28e1}"

# マージコミットは件名を問わないので除く。git が失敗したら、ここで止まる。
shas=$(git rev-list --no-merges "$base..$head" "^$before_rule")

status=0
for sha in $shas; do
  subject=$(git log -1 --format=%B "$sha" | first_line)
  subject_is_generated "$subject" && continue
  if ! subject_is_valid "$subject"; then
    echo "::error::${sha:0:7} の件名が決まりの形ではありません: $subject"
    status=1
  fi
done

exit "$status"

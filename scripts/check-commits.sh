#!/usr/bin/env bash
# PR のコミットの件名を確かめる。使い方: check-commits.sh <base> <head>
set -euo pipefail

# shellcheck source=commit-subject.sh
. "$(dirname "$0")/commit-subject.sh"

base="$1"
head="$2"

# この決まりより前のコミットには番号が無いので外す。
before_rule="${CHECK_COMMITS_BEFORE_RULE:-43dc223d06ba70d57097f19622ae2cff41ea28e1}"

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

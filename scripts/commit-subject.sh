# コミットの件名の決まり。.githooks/commit-msg と scripts/check-commits.sh が読み込む。

# 末尾の Issue 番号。
SUBJECT_ISSUE=' \(#[0-9]+\)$'

# 件名が決まりの形か：<種類>(<範囲>)!: <説明> (#番号)。説明は空にしない。
subject_is_valid() {
  printf '%s' "$1" | grep -Eq \
    '^(feat|fix|perf|refactor|docs|test|build|ci|chore|style|revert)(\([a-z0-9-]+\))?!?: [^ ].* \(#[0-9]+\)$'
}

# 件名はメッセージの最初の行（空行とコメントの行を除く）。フックと CI で同じ取り出し方にする。
first_line() {
  awk '!/^#/ && NF { sub(/[[:space:]]+$/, ""); print; exit }'
}

# git が自動で作る件名か（マージ、git revert、git commit --fixup / --squash）。
# マージの件名は git の既定の形に限る（amend したマージコミットにも MERGE_HEAD は無い）。
subject_is_generated() {
  case "$1" in
    "Merge branch '"*|"Merge branches '"*|"Merge remote-tracking branch '"*|"Merge tag '"*|"Merge commit '"*|"Merge pull request #"*) return 0 ;;
    'Revert "'*'"'|'fixup! '?*|'squash! '?*) return 0 ;;
    *) return 1 ;;
  esac
}

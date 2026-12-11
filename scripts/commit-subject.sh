# コミットの件名の決まり。.githooks/commit-msg と scripts/check-commits.sh が読み込む。

# 末尾の Issue 番号。
SUBJECT_ISSUE=' \(#[0-9]+\)$'

# 件名が決まりの形か：<種類>(<範囲>)!: <説明> (#番号)。説明は空にしない。
subject_is_valid() {
  printf '%s' "$1" | grep -Eq \
    '^(feat|fix|perf|refactor|docs|test|build|ci|chore|style|revert)(\([a-z0-9-]+\))?!?: [^ ].* \(#[0-9]+\)$'
}

# git が自動で作る件名か（git revert、git commit --fixup / --squash）。
# マージコミットは、呼ぶ側で別に扱う。
subject_is_generated() {
  case "$1" in
    'Revert "'*'"'|'fixup! '?*|'squash! '?*) return 0 ;;
    *) return 1 ;;
  esac
}

# コミットの件名の決まり。.githooks/commit-msg と scripts/check-commits.sh が読み込む。

# 種類と範囲の形（Issue 番号を除く）。
SUBJECT_FORM='^(feat|fix|perf|refactor|docs|test|build|ci|chore|style|revert)(\([a-z0-9-]+\))?!?: .+'
# 末尾の Issue 番号。
SUBJECT_ISSUE=' \(#[0-9]+\)$'

# git が自動で作る件名は、形を問わない。
subject_is_generated() {
  case "$1" in
    Merge*|Revert*|fixup!*|squash!*) return 0 ;;
    *) return 1 ;;
  esac
}

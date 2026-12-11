# shellcheck shell=bash
# コミットの件名の決まり。.githooks/commit-msg と scripts/check-commits.sh が読み込む。

# 末尾の Issue 番号があるか。
# grep -q をパイプで使うと、pipefail のもとで結果が不安定になるので、bash の =~ で判定する。
subject_has_issue() {
  local pattern=' \(#[0-9]+\)$'
  [[ $1 =~ $pattern ]]
}

# 件名が決まりの形か：<種類>(<範囲>)!: <説明> (#番号)。
# 範囲は CLAUDE.md の一覧のどれかか、省く。説明は空白だけにしない。
subject_is_valid() {
  local pattern='^(feat|fix|perf|refactor|docs|test|build|ci|chore|style|revert)(\((engine|cards|api|ffi|py|cli|carddata|diff)\))?!?: [^[:space:]].* \(#[0-9]+\)$'
  [[ $1 =~ $pattern ]]
}

# 件名は、メッセージの最初の空でない行（末尾の空白を除く）。フックと CI で同じ取り出し方にする。
# コメントの行（# で始まる行）は、git が保存の前に取り除く。フックは取り除く前の内容を読むので、
# 呼ぶ前に自分で除く。CI は保存された内容を読むので、除かない。
# 入力は最後まで読む（途中で閉じると、書き込む側の git が SIGPIPE で失敗する）。
first_line() {
  awk '!done && NF { sub(/[[:space:]]+$/, ""); print; done = 1 }'
}

# git が自動で作る件名か（git revert とその取り消し、git commit --fixup / --squash）。
# マージコミットは、件名ではなく親の数で判定する（フックと CI それぞれで行う）。
subject_is_generated() {
  case "$1" in
    'Revert "'*'"'|'Reapply "'*'"'|'fixup! '?*|'amend! '?*|'squash! '?*) return 0 ;;
    *) return 1 ;;
  esac
}

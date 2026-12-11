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
# # で始まる行は、エディタで書いたときは git が消すが、-m や -F では残る。
# どちらか分からないので、フックでは件名が # で始まれば拒む（件名はコメントより上に書く）。
# 入力は最後まで読む（途中で閉じると、書き込む側の git が SIGPIPE で失敗する）。
first_line() {
  awk '!done && NF { sub(/[[:space:]]+$/, ""); print; done = 1 }'
}

# git が自動で作る件名か（git revert とその取り消し）。フックと CI の両方で認める。
# マージコミットは、件名ではなく親の数で判定する（フックと CI それぞれで行う）。
subject_is_generated() {
  case "$1" in
    'Revert "'*'"'|'Reapply "'*'"') return 0 ;;
    *) return 1 ;;
  esac
}

# あとで git rebase --autosquash でまとめるための件名か（git commit --fixup / --squash）。
# 作業ブランチでは認めるが、squash しない運用なので PR に残してはいけない。CI では拒む。
subject_is_autosquash() {
  case "$1" in
    'fixup! '?*|'amend! '?*|'squash! '?*) return 0 ;;
    *) return 1 ;;
  esac
}

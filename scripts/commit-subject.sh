# shellcheck shell=bash
# コミットの件名の決まり。フックと CI が読み込む。

# grep -q をパイプで使うと pipefail のもとで不安定になるので =~ を使う。
subject_has_issue() {
  local pattern=' \(#[0-9]+\)$'
  [[ $1 =~ $pattern ]]
}

# <種類>(<範囲>)!: <説明> (#番号)
subject_is_valid() {
  local pattern='^(feat|fix|perf|refactor|docs|test|build|ci|chore|style|revert)(\((engine|cards|api|ffi|py|cli|carddata|diff)\))?!?: [^[:space:]].* \(#[0-9]+\)$'
  [[ $1 =~ $pattern ]]
}

# 最初の空でない行。途中で閉じると書き込む側が SIGPIPE で落ちるので、最後まで読む。
first_line() {
  awk '!done && NF { sub(/[[:space:]]+$/, ""); print; done = 1 }'
}

# git revert が作る件名
subject_is_generated() {
  case "$1" in
    'Revert "'*'"'|'Reapply "'*'"') return 0 ;;
    *) return 1 ;;
  esac
}

# --fixup / --squash の件名。squash しない運用なので CI では拒む。
subject_is_autosquash() {
  case "$1" in
    'fixup! '?*|'amend! '?*|'squash! '?*) return 0 ;;
    *) return 1 ;;
  esac
}

# コミットの件名の決まり。.githooks/commit-msg と scripts/check-commits.sh が読み込む。

# 末尾の Issue 番号。
SUBJECT_ISSUE=' \(#[0-9]+\)$'

# 件名が決まりの形か：<種類>(<範囲>)!: <説明> (#番号)。
# 範囲は CLAUDE.md の一覧のどれかか、省く。説明は空白だけにしない。
subject_is_valid() {
  printf '%s' "$1" | grep -Eq \
    '^(feat|fix|perf|refactor|docs|test|build|ci|chore|style|revert)(\((engine|cards|api|ffi|py|cli|carddata|diff)\))?!?: [^[:space:]].* \(#[0-9]+\)$'
}

# 件名は、メッセージの最初の空でない行（末尾の空白を除く）。フックと CI で同じ取り出し方にする。
# コメントの行（# で始まる行）は、git が保存の前に取り除く。フックは取り除く前の内容を読むので、
# 呼ぶ前に自分で除く。CI は保存された内容を読むので、除かない。
# 入力は最後まで読む（途中で閉じると、書き込む側の git が SIGPIPE で失敗する）。
first_line() {
  awk '!done && NF { sub(/[[:space:]]+$/, ""); print; done = 1 }'
}

# git が自動で作る、マージの件名か。フックだけが使う（amend したマージコミットには MERGE_HEAD が無い）。
# CI はマージコミットを親の数で除くので、使わない。
subject_is_merge() {
  case "$1" in
    "Merge branch '"*|"Merge branches '"*|"Merge remote-tracking branch '"*|"Merge tag '"*|"Merge commit '"*|"Merge pull request #"*) return 0 ;;
    *) return 1 ;;
  esac
}

# git が自動で作る件名か（git revert、git commit --fixup / --squash）。
subject_is_generated() {
  case "$1" in
    'Revert "'*'"'|'fixup! '?*|'squash! '?*) return 0 ;;
    *) return 1 ;;
  esac
}

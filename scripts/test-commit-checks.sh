#!/usr/bin/env bash
# コミットの件名の検査（.githooks/commit-msg と scripts/check-commits.sh）のテスト。
# 使い捨てのリポジトリを作り、通るべき件名と拒むべき件名を確かめる。
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

expect() {
  local want="$1" name="$2"
  shift 2
  local got=0
  "$@" >/dev/null 2>&1 || got=$?
  if { [ "$want" = ok ] && [ "$got" -ne 0 ]; } || { [ "$want" = ng ] && [ "$got" -eq 0 ]; }; then
    echo "失敗: ${name}（期待 ${want}、終了コード ${got}）"
    failures=$((failures + 1))
  fi
}

# 呼ぶ側の GIT_DIR などを外し、使い捨てのリポジトリだけを触るようにする。
# shellcheck disable=SC2046
unset $(git rev-parse --local-env-vars)
# 手元の global、system の git の設定（署名、フックの場所など）の影響を受けないようにする。
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
cd "$work"
git init -q -b main .
git config user.name test
git config user.email test@example.invalid
mkdir -p scripts .githooks
cp "$root/scripts/commit-subject.sh" "$root/scripts/check-commits.sh" scripts/
cp "$root/.githooks/commit-msg" .githooks/
git commit -q --allow-empty -m "PR の向き先"
base=$(git rev-parse HEAD)
# 向き先と決まりの境目の間に、番号の無い共有済みのコミットを置く。
git commit -q --allow-empty -m "決まりより前のコミット"
before=$(git rev-parse HEAD)
git switch -q -c feat/12-example

# フック：件名を書いたファイルを渡して、終了コードと書き換えた件名を見る。
hook() {
  printf '%s\n' "$1" > msg
  bash .githooks/commit-msg msg
}
hook_result() {
  hook "$1" >/dev/null 2>&1 || true
  head -1 msg
}
expect ok "番号あり" hook "feat(engine): 乱数を足す (#11)"
expect ok "番号なしはブランチ名から付ける" hook "feat(engine): 乱数を足す"
[ "$(hook_result 'feat(engine): 乱数を足す')" = "feat(engine): 乱数を足す (#12)" ] \
  || { echo "失敗: ブランチ名の番号が付かない"; failures=$((failures + 1)); }
[ "$(hook_result 'fix: C:\new')" = 'fix: C:\new (#12)' ] \
  || { echo "失敗: 件名の \\ が化ける"; failures=$((failures + 1)); }
expect ng "説明が空" hook "feat: (#3)"
expect ng "種類が無い" hook "直した"
expect ng "Merge で始まる普通の件名" hook "Merged settings"
expect ng "範囲の誤記" hook "fix(engnie): 直す (#3)"
expect ng "説明がタブだけ" hook "$(printf 'feat:\t (#3)')"
expect ng "マージでないのにマージの件名" hook "Merge branch 'main' into feat/12-example"
expect ok "amend の fixup の件名" hook "amend! feat: x (#1)"
expect ok "revert の取り消しの件名" hook 'Reapply "feat: x (#1)"'
expect ok "revert の件名" hook 'Revert "feat: x (#1)"'
expect ok "fixup の件名" hook "fixup! feat: x (#1)"
expect ng "件名が # で始まる（-m で残ったコメント）" hook "$(printf '# memo\n\nfix: y')"

# マージコミットを件名を変えずに amend するときは通す。
git switch -q -c side
git commit -q --allow-empty -m "feat: 横 (#12)"
git switch -q feat/12-example
# 本物のマージで、フック（MERGE_HEAD の経路）が通すことを確かめる。
git config core.hooksPath .githooks
expect ok "本物のマージ" git merge -q --no-ff --no-edit -m "Merge updates" side
git config --unset core.hooksPath
expect ok "マージコミットの amend" hook "Merge updates"
expect ng "マージの上の普通のコミット" hook "Merge updates 2"
git reset -q --hard HEAD~1

# CI：基準より後のコミットだけを検査する。
export CHECK_COMMITS_BEFORE_RULE="$before"
check() { bash scripts/check-commits.sh "$base" HEAD; }
git commit -q --allow-empty -m "feat: 正しい (#12)" -m "本文"
expect ok "正しい件名だけ" check
git commit -q --allow-empty -m "Revert \"feat: 正しい (#12)\""
expect ok "revert は通す" check
git commit -q --allow-empty -m "fixup! feat: 正しい (#12)"
expect ng "fixup は PR に残さない" check
git reset -q --hard HEAD~1
git commit -q --allow-empty -m "fix: 件名 (#12)
本文を空行なしで続けた"
expect ok "件名の次の行は件名に含めない" check
expect ng "境目を外すと、番号の無い共有済みのコミットで失敗する" \
  env CHECK_COMMITS_BEFORE_RULE="$base" bash scripts/check-commits.sh "$base" HEAD
# 引数の長さの上限を避けるため、本文は標準入力で渡す。
{ printf 'feat: 長い本文 (#12)\n\n'; head -c 200000 /dev/zero | tr '\0' 'a'; echo; } | git commit -q --allow-empty -F -
expect ok "長い本文でも止まらない" check
git commit -q --allow-empty -m "Merge branch 'x' into feat/12-example"
expect ng "1 つの親のコミットは、マージの件名でも検査する" check
git reset -q --hard HEAD~1
git commit -q --allow-empty --cleanup=verbatim -m "# 作業メモ" -m "fix: 修正 (#12)"
expect ng "保存された件名が # で始まる" check
git reset -q --hard HEAD~1
git commit -q --allow-empty -m "Merged settings"
expect ng "形の違う件名" check
expect ng "存在しない基準" bash scripts/check-commits.sh does-not-exist HEAD

if [ "$failures" -ne 0 ]; then
  echo "${failures} 件失敗"
  exit 1
fi
echo "すべて通った"

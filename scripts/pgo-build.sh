#!/usr/bin/env bash
# ptcg-cli と ptcg-py の wheel を PGO でビルドし、target/pgo/dist に置く。
# 使い方: scripts/pgo-build.sh [cards.json deck.txt ... | --sample]
# 省くと data/ のカードとデッキ、無ければ架空のカード（--sample）の対戦を記録する。
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
# mise は、タスクをリポジトリの一番上に移ってから動かす。
start=${MISE_ORIGINAL_CWD:-$PWD}
cd "$root"
# 記録の置き場所の指定より優先されるため。
unset LLVM_PROFILE_FILE

if [ $# -eq 0 ]; then
  if [ -f data/cards.json ] && compgen -G "data/decks/*.txt" >/dev/null; then
    set -- data/cards.json data/decks/*.txt
  else
    set -- --sample
  fi
  start=$root
fi
py_tests="$root/crates/ptcg-py/tests/data"
sample=
if [ "$1" = --sample ]; then
  [ $# -eq 1 ] || { echo "--sample にはほかの引数を付けられない" >&2; exit 2; }
  sample=1
  echo "架空のカードの対戦を記録する"
  # ptcg-cli は、カードを渡さないと、対戦ごとに架空のデッキを組む。
  cli_args=()
  py_args=("$py_tests/cards.json" "$py_tests/fire.txt" "$py_tests/water.txt")
else
  [ $# -ge 2 ] || { echo "デッキのファイルも渡す" >&2; exit 2; }
  py_args=()
  for file in "$@"; do
    case "$file" in /*) ;; *) file="$start/$file" ;; esac
    [ -f "$file" ] || { echo "ファイルが無い: $file" >&2; exit 2; }
    py_args+=("$file")
  done
  echo "実カードの対戦を記録する: ${py_args[*]}"
  cli_args=(--cards "${py_args[0]}")
  for deck in "${py_args[@]:1}"; do cli_args+=(--deck "$deck"); done
fi

target="${CARGO_TARGET_DIR:-$root/target}"
case "$target" in /*) ;; *) target="$root/$target" ;; esac
pgo="$target/pgo"
raw="$pgo/raw"
profile="$pgo/merged.profdata"
dist="$pgo/dist"
# 途中で失敗したとき、前にできたものを新しいものと間違えないようにする。
rm -rf "$dist"

# 記録をまとめるツールは、rustc と同じ版の LLVM でないと読めない。
profdata="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/llvm-profdata"
[ -x "$profdata" ] || rustup component add llvm-tools

# 利用者の指定に足す。cargo と同じく、CARGO_ENCODED_RUSTFLAGS があれば RUSTFLAGS は見ない。
separator=$'\x1f'
if [ -n "${CARGO_ENCODED_RUSTFLAGS+set}" ]; then
  user_flags=$CARGO_ENCODED_RUSTFLAGS
else
  read -r -d '' -a words <<<"${RUSTFLAGS:-}" || true
  user_flags=$(IFS=$separator; echo "${words[*]-}")
fi

# build <段階> <rustc の指定>：ふだんのビルドとは別の場所に作る。
build() {
  export CARGO_TARGET_DIR="$pgo/$1" CARGO_ENCODED_RUSTFLAGS="${user_flags:+$user_flags$separator}$2"
  cargo build --release --locked -p ptcg-cli
  rm -rf "$pgo/$1/dist"
  maturin build --release --locked --manifest-path crates/ptcg-py/Cargo.toml --out "$pgo/$1/dist"
}

# 記録と確認で、同じ対戦を行う。空の配列の書き方は、macOS の bash 3.2 のため。
play() {
  "$pgo/$1/release/ptcg-cli" random --games 400 --seed 7 ${cli_args[@]+"${cli_args[@]}"} | tail -n 1
}

build generate "-Cprofile-generate=$raw"
# ビルドの途中で動くプログラム（build.rs など）の記録を捨てる。
rm -rf "$raw" "$pgo/site"
before=$(play generate)
python -m zipfile -e "$pgo"/generate/dist/*.whl "$pgo/site"
PYTHONPATH="$pgo/site" python scripts/pgo-record.py "${py_args[@]}"
"$profdata" merge -o "$profile" "$raw"/*.profraw

# 記録の中身が変わっても、cargo が前のビルドを使い回さないようにする。
rm -rf "$pgo/use"
build use "-Cprofile-use=$profile"
after=$(play use)
if [ "$before" != "$after" ]; then
  echo "対戦の結果が変わった: $before → $after" >&2
  exit 1
fi

mkdir -p "$dist"
cp "$pgo/use/release/ptcg-cli" "$pgo"/use/dist/*.whl "$dist/"
echo "できたもの:"
ls "$dist"/*
if [ -n "$sample" ]; then
  echo "架空のカードで記録した。実カードで記録するより効果が小さい"
fi

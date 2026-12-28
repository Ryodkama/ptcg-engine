#!/usr/bin/env bash
# ptcg-ffi をビルドし、C で書いた例を動かす。コンパイラーは CC で変えられる。
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

cargo build --locked -p ptcg-ffi
target="${CARGO_TARGET_DIR:-$root/target}"
library="$target/debug"
out="$target/ffi-test"
mkdir -p "$out"

example=crates/ptcg-ffi/examples/table.c
flags=(-std=c11 -Wall -Wextra -Wpedantic -Werror -g -I crates/ptcg-ffi/include)
if [ "${OS:-}" = Windows_NT ]; then
  # Rust の既定と同じく、MSVC の形でリンクする。
  "${CC:-clang}" "${flags[@]}" -D_CRT_SECURE_NO_WARNINGS "$example" -o "$out/table.exe" "$library/ptcg_ffi.dll.lib"
  cp "$library/ptcg_ffi.dll" "$out/"
  table="$out/table.exe"
else
  # メモリの誤りと、Linux では漏れも調べる。
  "${CC:-cc}" "${flags[@]}" -fsanitize=address "$example" -o "$out/table" \
    -L "$library" -lptcg_ffi -Wl,-rpath,"$library"
  table="$out/table"
fi

for seed in 1 2; do
  "$table" crates/ptcg-api/examples/json_table/cards.json "$seed"
done

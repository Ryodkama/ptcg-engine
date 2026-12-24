#!/usr/bin/env bash
# ptcg-py を仮想環境に入れて、Python のテストを実行する。不変条件も確かめるよう、デバッグビルドにする。
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

# Windows でも、入出力を UTF-8 にそろえる。
export PYTHONUTF8=1

# target/ に置くと、CI のキャッシュが中身の一部だけを消す。
venv="$root/.py-venv"
if [ "${OS:-}" = Windows_NT ]; then
  python="$venv/Scripts/python.exe"
else
  python="$venv/bin/python"
fi
# 壊れているか、mise の Python と版が違えば作り直す。
if [ ! -f "$venv/pyvenv.cfg" ] || [ "$("$python" -V 2>/dev/null)" != "$(python -V)" ]; then
  rm -rf "$venv"
  python -m venv "$venv"
fi

cli=$(cargo build --locked -p ptcg-cli --message-format=json |
  "$python" -c 'import json, sys; print([m["executable"] for m in map(json.loads, sys.stdin) if m.get("executable")][-1])' |
  tr -d '\r')

VIRTUAL_ENV="$venv" maturin develop --locked --manifest-path crates/ptcg-py/Cargo.toml
PTCG_CLI="$cli" "$python" -m unittest discover -s crates/ptcg-py/tests "$@"

#!/usr/bin/env bash
# ptcg-py を仮想環境に入れて、Python のテストを実行する。不変条件も確かめるよう、デバッグビルドにする。
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

# Windows でも、入出力を UTF-8 にそろえる。
export PYTHONUTF8=1

venv="$root/target/py-venv"
[ -d "$venv" ] || python -m venv "$venv"
python="$venv/bin/python"
# Windows
[ -e "$python" ] || python="$venv/Scripts/python.exe"

cli=$(cargo build --locked -p ptcg-cli --message-format=json |
  "$python" -c 'import json, sys; print([m["executable"] for m in map(json.loads, sys.stdin) if m.get("executable")][-1])' |
  tr -d '\r')

VIRTUAL_ENV="$venv" maturin develop --locked --manifest-path crates/ptcg-py/Cargo.toml
PTCG_CLI="$cli" "$python" -m unittest discover -s crates/ptcg-py/tests "$@"

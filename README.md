# ptcg-engine

## Python から使う

`mise install` のあと、仮想環境を有効にして `maturin develop --release --manifest-path crates/ptcg-py/Cargo.toml` を実行する。例は `crates/ptcg-py/examples/`、型と説明は `crates/ptcg-py/ptcg_py.pyi`、テストは `mise run py:test`。速さが要るときは、対戦の記録で最適化した wheel を `mise run build:pgo` で作る（`docs/design-runtime.md` の 4.8）。

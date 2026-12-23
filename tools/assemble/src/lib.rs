//! 効果文からの組み立て（docs/design-cards.md 10 章、カードの登録の段階 2）。
//!
//! ワザの効果文を文に分け、つなぎの規則（「その後、」「コインを1回投げオモテなら、」など）と
//! 句の型（文と効果の木の部品の対応）に当てはめて、ワザの定義を組み立てる。すべての文が完全に
//! 当てはまったときだけ組み立て、一部でも当てはまらなければ理由を返す（10.4）。
//!
//! 組み立てはカードを取り込むときに行い、対戦に使うライブラリとバイナリには含めない（10.5）。
//! 型の照合（`{n}` など）とワザの部品は、手で書く登録と同じもの（[`ptcg_cards::parts`]）を使う。
//! 組み立てた効果を Rust のファイルに書き出すのは #156。

mod assemble;
mod matcher;
mod phrase;
mod sentence;
mod slot;
#[cfg(test)]
mod tests;

pub use assemble::{
    Assembler, Assembly, CardContext, Face, PhraseUse, Rejection, Rule, Step, TableError,
};
pub use phrase::BuildError;

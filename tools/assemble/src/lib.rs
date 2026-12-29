//! 効果文からの組み立て（docs/design-cards.md 10 章、カードの登録の段階 2）。
//!
//! ワザ、特性、トレーナーズの効果文を文に分け、つなぎの規則（「その後、」「コインを1回投げオモテなら、」など）と
//! 句の型（文と効果の木の部品の対応）に当てはめて、ワザの定義を組み立てる。すべての文が完全に
//! 当てはまったときだけ組み立て、一部でも当てはまらなければ理由を返す（10.4）。文に分けると意味が
//! 決まらない効果文は、分ける前に全体の型に当てはめる。
//!
//! 組み立てはカードを取り込むときに行い、対戦に使うライブラリとバイナリには含めない（10.5）。
//! 型の照合（`{n}` など）とワザの部品は、登録と同じもの（[`ptcg_cards::parts`]）を使う。
//! 組み立てた効果は [`generate`] が登録のファイルにし、`ptcg-cards` にコミットする。

mod assemble;
mod cards;
mod code;
mod describe;
mod generate;
mod matcher;
mod phrase;
mod reword;
mod sentence;
mod slot;
#[cfg(test)]
mod tests;
mod usage;
mod whole;

pub use assemble::{
    Assembler, Assembly, CardContext, Face, PhraseUse, Rejection, Rule, Scope, Step, TableError,
};
pub use cards::{AttackCase, AttackCases, UsageCase, UsageCases, UsageDef, UsageHolder};
pub use generate::{DoubleDefinitions, Generated, Module, generate};
pub use phrase::BuildError;
pub use usage::UsageAssembly;

//! 効果文の全体の型：文に分けると意味が決まらない効果文の、全体と定義の対応
//! （docs/design-cards.md 10.3）。
//!
//! 文ごとに意味が決まる効果文は、ここではなく句の型（[`crate::phrase`]）に書く。全体の型は文に
//! 分ける前に照合し、文ごとの組み立てでも読める効果文はエラーにする。1 つの効果文の定義を
//! 1 か所だけにするため。

use std::fmt;

use ptcg_cards::parts::{AttackText, TrainerText, before_damage, effects, times_damage};
use ptcg_engine::{
    Ability, CardFilter, CardSource, CardZone, Destination, Effect, Expr, PlayerSpec,
};

use crate::assemble::{find, unsupported, use_of};
use crate::matcher::Matcher;
use crate::phrase::{Bound, BuildError, Keyed, Vars};
use crate::{CardContext, PhraseUse, Rejection, Scope, Step};

/// 効果文の全体の型。`T` は、ワザなら [`AttackText`]、特性なら [`Ability`]、トレーナーズなら
/// [`TrainerText`]。
pub(crate) struct Whole<T> {
    /// 型。変数は句の型と同じ。
    pub(crate) key: &'static str,
    /// 型の値から定義を作る。
    pub(crate) build: fn(&Bound, &mut Vars) -> Result<T, BuildError>,
}

impl<T> fmt::Debug for Whole<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Whole").field("key", &self.key).finish()
    }
}

impl<T> Keyed for Whole<T> {
    fn key(&self) -> &'static str {
        self.key
    }
}

/// ワザの効果文の全体の型。型ごとに、`ptcg-cards` に `#[effect_test]` のテストが要る。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // 「見せたエネルギー」は、ダメージを決めるために見せたカードを指す。トラッシュは誰にも見えるので、
    // 「見せ」る命令は要らない。もどすエネルギーが無ければ、山札も切らない（上級ガイド p.61）。
    Whole {
        key: "自分のトラッシュにある「基本{type}エネルギー」をすべて相手に見せ、その枚数×{n}ダメージ。\
              その後、見せたエネルギーを山札にもどして切る。",
        build: |p, v| {
            let shown = v.fresh()?;
            let collect = Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergyOf(p.params.energy_type(0)?),
                store: shown,
            };
            let put_back = Effect::MoveCards {
                cards: shown,
                to: Destination::DeckTop,
            }
            .and_then(Effect::ShuffleDeck {
                player: PlayerSpec::You,
            });
            Ok(before_damage(collect)
                .and(times_damage(Expr::Count(shown), p.n(0)?))
                .and(effects(put_back)))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[];

/// 正規化した効果文 `text` を、全体の型の表 `table` か、文ごとの組み立て `by_sentence` で読む。
/// `make` は、全体の型の読み方と定義から結果を作る。
///
/// # Errors
///
/// 両方で読めるときと、どちらでも読めないとき。
pub(crate) fn read<T: 'static, A>(
    table: &Matcher<Whole<T>>,
    text: &str,
    card: CardContext<'_>,
    make: impl FnOnce(Step, T) -> A,
    by_sentence: impl FnOnce() -> Result<A, Rejection>,
) -> Result<A, Rejection> {
    let Some(matched) = find(table, text, text, card)? else {
        return by_sentence();
    };
    let key = matched.phrase.key;
    match by_sentence() {
        Ok(_) => {
            return Err(Rejection::DefinedTwice {
                text: text.to_owned(),
                whole: key,
            });
        }
        // 文の定義が重なっていることを、全体の型で隠さない
        Err(rejection) if rejection.is_double_definition() => return Err(rejection),
        Err(_) => {}
    }
    let made = (matched.phrase.build)(&matched.bound, &mut Vars::default())
        .map_err(|error| unsupported(text, &error))?;
    let step = Step {
        text: text.to_owned(),
        rules: Vec::new(),
        phrase: Some(PhraseUse {
            scope: Scope::Whole,
            ..use_of(key, &matched)
        }),
    };
    Ok(make(step, made))
}

#[cfg(test)]
mod tests {
    use ptcg_engine::Var;

    use super::*;
    use crate::Assembler;

    const TABLE: &[Whole<AttackText>] = &[
        Whole {
            key: "知らない文を{n}回。見せたカードを切る。",
            build: |p, v| Ok(times_damage(Expr::Count(v.fresh()?), p.n(0)?)),
        },
        Whole {
            key: "自分の山札を{n}枚引く。",
            build: |_, _| Ok(AttackText::default()),
        },
        Whole {
            key: "二重の文{n}。",
            build: |_, _| Ok(AttackText::default()),
        },
        Whole {
            key: "二重の文1。",
            build: |_, _| Ok(AttackText::default()),
        },
    ];

    fn read(text: &str) -> Result<crate::Assembly, Rejection> {
        let mut assembler = Assembler::new().unwrap();
        assembler.whole_attacks = Matcher::new(TABLE).unwrap();
        let context = CardContext {
            card_of: &|_| None,
            attacks: &[],
        };
        assembler.attack(text, context)
    }

    #[test]
    fn a_whole_text_is_read_before_it_is_split() {
        let assembly = read("知らない文を 3回。見せたカードを切る。").unwrap();
        assert_eq!(*assembly.parts(), times_damage(Expr::Count(Var(0)), 3));
        let [step] = assembly.steps.as_slice() else {
            panic!("{:?}", assembly.steps);
        };
        assert_eq!(step.text, "知らない文を3回。見せたカードを切る。");
        assert_eq!(
            step.describe(),
            "全体 知らない文を{n}回。見せたカードを切る。（値 3）"
        );
        // 効果文の一部だけには当てはめない
        assert!(read("知らない文を3回。").is_err());
    }

    #[test]
    fn a_text_read_both_ways_is_an_error() {
        let text = "自分の山札を2枚引く。";
        assert_eq!(
            read(text),
            Err(Rejection::DefinedTwice {
                text: text.to_owned(),
                whole: "自分の山札を{n}枚引く。",
            })
        );
        assert!(read("二重の文2。").is_ok());
        assert!(matches!(
            read("二重の文1。"),
            Err(error @ Rejection::Ambiguous { .. }) if error.is_double_definition()
        ));
    }
}

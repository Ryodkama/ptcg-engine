//! カードを見せる、もどす、枚数で決まる効果文の全体の型（[`super`]、#259）。

use ptcg_cards::parts::{
    AttackText, TrainerText, before_damage, bonus_damage, effects, times_damage,
};
use ptcg_engine::{
    CardFilter, CardSource, CardZone, Effect, Expr, PlayerSpec, Selection, Target, Var,
};

use super::Whole;
use crate::phrase::{BuildError, hand_of, mul, return_and_shuffle, up_to};

const YOU: PlayerSpec = PlayerSpec::You;

/// 自分の手札から `filter` のカードを選び、相手に見せる。
fn show_from_hand(filter: CardFilter, selection: Selection, shown: Var) -> Effect {
    Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: hand_of(YOU),
            filter,
            selection,
            store: shown,
        },
        Effect::Reveal { cards: shown },
    ])
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // 好きな枚数だけ見せてよい（公式 Q&A のビークイン「ハニーラッシュ」）。見せなければ、山札も切らない
    // （上級ガイド p.61）。
    Whole {
        key: "自分の手札から「{card_name}」を好きなだけ相手に見せて、その枚数×{n}ダメージ追加。\
              その後、見せた「{card_name}」を山札にもどして切る。",
        build: |p, v| {
            if p.params.card(0)? != p.params.card(1)? {
                return Err(BuildError::Unsupported("もどすカードの名前が違う"));
            }
            let shown = v.fresh()?;
            let named = CardFilter::SameName(p.params.card(0)?);
            Ok(
                before_damage(show_from_hand(named, Selection::AnyNumber, shown))
                    .and(bonus_damage(mul(Expr::Count(shown), p.n(0)?)))
                    .and(effects(return_and_shuffle(YOU, shown))),
            )
        },
    },
    // 手札の化石は、ポケモンではない。手札では特性が働かないので、タイプはカードに書かれたもの（公式 Q&A の
    // カクレオン「カラフルウィップ」）。
    Whole {
        key: "自分の手札からポケモンを好きなだけ相手に見せて、見せたポケモンのタイプの数×{n}ダメージ。",
        build: |p, v| {
            let shown = v.fresh()?;
            let show = show_from_hand(CardFilter::Pokemon, Selection::AnyNumber, shown);
            Ok(before_damage(show).and(times_damage(Expr::TypesOf(shown), p.n(0)?)))
        },
    },
    // 1 枚も選ばないことが、のぞまないことになる。
    Whole {
        key: "のぞむなら、自分の手札から「{card_name}」を1枚選び、相手に見せる。その場合、{n}ダメージ追加。",
        build: |p, v| {
            let shown = v.fresh()?;
            let named = CardFilter::SameName(p.params.card(0)?);
            Ok(before_damage(show_from_hand(named, up_to(1), shown))
                .and(bonus_damage(mul(Expr::Count(shown), p.n(0)?))))
        },
    },
    // 0 枚を選ぶことが、のぞまないことになる。
    Whole {
        key: "のぞむなら、自分の山札を上から{n}枚までトラッシュし、その枚数×{n}ダメージ追加。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let most = u8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("トラッシュする枚数が多すぎる"))?;
            let discard = Effect::discard_deck_top_up_to(YOU, most, discarded);
            Ok(before_damage(discard).and(bonus_damage(mul(Expr::Count(discarded), p.n(1)?))))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 「（このカードをのぞく）」：使っているカードは、使い終わるまでトラッシュに無い（公式 Q&A のダークトリニティ）。
    Whole {
        key: "自分のバトルポケモンのHPを「{n}」回復する。\
              自分のトラッシュにある「{card_name}」（このカードをのぞく）1枚につき、\
              回復するHPは「{n}」多くなる。",
        build: |p, _| {
            let same = Expr::CardsMatching {
                from: CardSource::Zone {
                    player: YOU,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::SameName(p.params.card(0)?),
            };
            let more = mul(same, p.n(1)?);
            Ok(Effect::Heal {
                target: Target::Active(YOU),
                amount: Expr::Add(Box::new(Expr::Const(p.n(0)?)), Box::new(more)),
            }
            .into())
        },
    },
];

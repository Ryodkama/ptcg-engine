//! 特性とトレーナーズだけが使う句の型。意味が同じ文は、ワザの句の型（[`super::PHRASES`]）を使う。

use ptcg_cards::parts::bonus_damage;
use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cmp, Cond, ContinuousEffect, DamageCondition, DeckEnd,
    Destination, Duration, Effect, Expr, Flips, Hp, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, PrizeSource, Recipients, Selection, Stage, SwitchReceiver, Target, Var, Whose,
};

use super::{
    Bound, BuildError, Condition, Follow, Phrase, Piece, Vars, at_least_one, attach_chosen_among,
    attach_to_one_of, attachable, choose_pokemon, condition, discard_all, effect, energy_filter,
    evolve_own_field, evolve_this, exactly, hand_of, look_at_hand, move_chosen, mul, not, on_who,
    only_one, own_deck, shuffle_if_any, units, up_to,
};
use crate::slot::{SlotValue, name_part, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// 「残りのカードは〜」。見たカードと選んだカードから、残りの扱いを作る。
type Rest = fn(looked: Var, chosen: Var, vars: &mut Vars) -> Result<Vec<Effect>, BuildError>;

/// 山札を見て選ぶ句（[`Piece::Look`]）に続く文と、残りの扱い。
pub(crate) const RESTS: &[(&str, Rest)] = &[
    // もどすカードが無くても切る（公式 Q&A のマサキの転送）。
    (
        "残りのカードは山札にもどして切る。",
        |_, _, _| Ok(vec![Effect::ShuffleDeck { player: YOU }]),
    ),
    (
        "残りのカードはすべてウラにして切り、山札の下にもどす。",
        hide_rest,
    ),
    (
        "残りのカードはウラにして切り、山札の下にもどす。",
        hide_rest,
    ),
    (
        "残りのカードはトラッシュする。",
        |looked, _, vars| {
            let rest = vars.fresh()?;
            Ok(vec![discard_all(
                CardSource::Looked(looked),
                CardFilter::Any,
                rest,
            )])
        },
    ),
    (
        "残りのカードはロストゾーンに置く。",
        |looked, _, vars| {
            let cards = vars.fresh()?;
            Ok(vec![
                Effect::CollectCards {
                    from: CardSource::Looked(looked),
                    filter: CardFilter::Any,
                    store: cards,
                },
                Effect::MoveCards {
                    cards,
                    to: Destination::LostZone,
                },
            ])
        },
    ),
    (
        "残りのカードは、山札の下にもどす。",
        |looked, _, vars| Ok(vec![Effect::put_looked_on_bottom(looked, vars.fresh()?)]),
    ),
    (
        "残りのカードは好きな順番に入れ替えて、山札の下にもどす。",
        |looked, _, vars| {
            let cards = vars.fresh()?;
            Ok(vec![
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Looked(looked),
                    filter: CardFilter::Any,
                    selection: Selection::All,
                    store: cards,
                },
                Effect::MoveCards {
                    cards,
                    to: Destination::DeckBottom,
                },
            ])
        },
    ),
    (
        "残りのカードは手札に加える。",
        |looked, _, vars| {
            let cards = vars.fresh()?;
            Ok(vec![
                Effect::CollectCards {
                    from: CardSource::Looked(looked),
                    filter: CardFilter::Any,
                    store: cards,
                },
                Effect::MoveCards {
                    cards,
                    to: Destination::Hand,
                },
            ])
        },
    ),
    (
        "残りのカードは好きな順番に入れ替えて、山札の上にもどす。",
        |looked, _, vars| {
            let cards = vars.fresh()?;
            Ok(vec![
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Looked(looked),
                    filter: CardFilter::Any,
                    selection: Selection::All,
                    store: cards,
                },
                Effect::MoveCards {
                    cards,
                    to: Destination::DeckTop,
                },
            ])
        },
    ),
];

pub(crate) fn hide_rest(looked: Var, _: Var, vars: &mut Vars) -> Result<Vec<Effect>, BuildError> {
    Ok(hide(CardSource::Looked(looked), vars.fresh()?).to_vec())
}

/// `from` のカードをすべてウラにして切り、山札の下にもどす。
fn hide(from: CardSource, store: Var) -> [Effect; 2] {
    [
        Effect::CollectCards {
            from,
            filter: CardFilter::Any,
            store,
        },
        Effect::ShuffleToDeckBottom { cards: store },
    ]
}

/// 「その後、」のあとにだけ置ける句の型と、前の文の句の型（[`super::AFTER_THEN`] と同じ形）。
pub(crate) const AFTER_THEN: &[(&str, &[&str])] = &[
    ("相手は山札を{n}枚引く。", &[]),
    ("それぞれ山札を{n}枚引く。", BOTH_HANDS),
    (
        "それぞれ自分のサイドの残り枚数ぶん、山札を引く。",
        BOTH_HANDS,
    ),
    ("自分は{n}枚、相手は{n}枚、山札を引く。", BOTH_HANDS),
    (
        "コインを1回投げ、オモテなら{n}枚、ウラなら{n}枚、山札を引く。",
        &["自分の手札をすべて山札にもどして切る。"],
    ),
    ("つけたポケモンのHPを「{n}」回復する。", ATTACHES_TO_ONE),
    ("つけたポケモンのHPをすべて回復する。", ATTACHES_TO_ONE),
    ("つけたポケモンにダメカンを{n}個のせる。", ATTACHES_TO_ONE),
    (
        "おたがいのプレイヤーは、それぞれコインを1回投げ、オモテなら{n}枚、ウラなら{n}枚、山札を引く。",
        BOTH_HANDS,
    ),
    ("相手はのぞむなら、山札を{n}枚引く。", &[]),
    (
        "回復したポケモンについているエネルギーを、すべてトラッシュする。",
        &[
            "自分の{kind}全員のHPを、すべて回復する。",
            "自分のバトル場の{kind}のHPを、すべて回復する。",
        ],
    ),
    (
        "新しいバトルポケモンを{condition}にする。",
        &[
            "自分のベンチの{type}ポケモン（「{card_name}」をのぞく）を{n}匹選び、バトルポケモンと入れ替える。",
        ],
    ),
    (
        "進化させたポケモンに、ダメカンを{n}個のせる。",
        &[
            "このポケモンから進化するカードを、自分の手札から{n}枚選び、このポケモンにのせて進化させる。",
        ],
    ),
    (
        "回復したポケモンについているエネルギーを、すべて手札にもどす。",
        HEALS_ONE,
    ),
];

/// おたがいの手札を山札にもどす句の型。
const BOTH_HANDS: &[&str] = &[
    "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。",
    "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。",
];

/// エネルギーを 1 匹につける句の型。
const ATTACHES_TO_ONE: &[&str] = &[
    "自分の山札から{cards}を{n}枚選び、{to}につける。",
    "{pile}から{cards}を{n}枚選び、{mine}につける。",
    "{pile}から{cards}を{n}枚選び、{to}につける。",
    "自分の山札から「{card_name}」を{n}枚選び、{to}につける。",
];

/// 1 匹を選んで回復する句の型。
const HEALS_ONE: &[&str] = &["自分の「メガシンカex」{n}匹のHPを、すべて回復する。"];

/// すぐ前の文が、これらの句の型でなければならない句の型。
pub(crate) const AFTER: &[(&str, &[&str])] = &[
    ("さらに{n}枚引く。", DRAWS),
    (
        "そのカードをトラッシュする。",
        &["自分の山札を上から{n}枚見て、もとにもどす。"],
    ),
];

/// 自分の山札を引く句の型。
const DRAWS: &[&str] = &["自分の山札を{n}枚引く。"];

pub(crate) fn draw(player: PlayerSpec, count: Expr) -> Effect {
    Effect::Draw { player, count }
}

/// おたがいのプレイヤーが、自分、相手の順に行う。
pub(crate) fn both(make: impl Fn(PlayerSpec) -> Effect) -> Result<Piece, BuildError> {
    effect(Effect::seq([make(YOU), make(OPPONENT)]))
}

/// 山札を見て選ぶところまで。
pub(crate) struct Looked {
    /// 見る、選ぶ、の順。
    effects: Vec<Effect>,
    looked: Var,
    chosen: Var,
    /// 満たさなければ、山札を見ずに終える条件。
    needed: Option<Cond>,
}

/// 山札の `end` から `count` 枚見て、`filter` のカードを `selection` の数だけ選ぶ。
pub(crate) fn look(
    end: DeckEnd,
    count: u16,
    filter: CardFilter,
    selection: Selection,
    vars: &mut Vars,
) -> Result<Looked, BuildError> {
    let (looked, chosen) = (vars.fresh()?, vars.fresh()?);
    let count = Expr::Const(count);
    let look = match end {
        DeckEnd::Top => Effect::LookAtDeckTop {
            player: YOU,
            count,
            store: looked,
        },
        DeckEnd::Bottom => Effect::LookAtDeckBottom {
            player: YOU,
            count,
            store: looked,
        },
    };
    let choose = Effect::ChooseCards {
        chooser: YOU,
        from: CardSource::Looked(looked),
        filter,
        selection,
        store: chosen,
    };
    Ok(Looked {
        effects: vec![look, choose],
        looked,
        chosen,
        needed: None,
    })
}

impl Looked {
    pub(crate) fn then(mut self, effect: Effect) -> Result<Piece, BuildError> {
        self.effects.push(effect);
        Ok(Piece::Look {
            effects: self.effects,
            looked: self.looked,
            chosen: self.chosen,
            needed: self.needed,
        })
    }

    pub(super) fn into_hand(self, revealed: bool) -> Result<Piece, BuildError> {
        let (cards, to) = (self.chosen, Destination::Hand);
        self.then(if revealed {
            Effect::MoveCardsRevealed { cards, to }
        } else {
            Effect::MoveCards { cards, to }
        })
    }

    /// 選んだポケモンをベンチに出す。空きが無ければ、山札を見ずに終える（上級ガイド p.31）。
    pub(crate) fn onto_bench(mut self) -> Result<Piece, BuildError> {
        self.needed = Some(at_least_one(Expr::BenchRoom(YOU)));
        let (cards, to) = (self.chosen, Destination::Bench);
        self.then(Effect::MoveCards { cards, to })
    }

    /// 選んだカード。
    pub(crate) fn chosen(&self) -> Var {
        self.chosen
    }

    /// 見たカード。
    pub(crate) fn looked(&self) -> Var {
        self.looked
    }

    /// 選んだエネルギーを、`to` の `among` のポケモンに好きなようにつける。
    fn attach_freely(
        mut self,
        to: PokemonGroup,
        among: PokemonFilter,
        vars: &mut Vars,
    ) -> Result<Piece, BuildError> {
        let (card, pokemon) = (vars.fresh()?, vars.fresh()?);
        let attach = Effect::attach_freely_among(self.chosen, to, among, card, pokemon);
        // 場には必ず自分のポケモンがいるので、「自分のポケモンに」なら確かめない。
        let anyone = (to, among) == (PokemonGroup::Field(YOU), PokemonFilter::Any);
        self.needed = (!anyone).then(|| Cond::has_pokemon(to, among));
        self.then(attach)
    }
}

/// 山札の上から見て選び、相手に見せて手札に加える。
fn look_to_hand(
    p: &Bound,
    selection: Selection,
    filter: CardFilter,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    look(DeckEnd::Top, p.n(0)?, filter, selection, vars)?.into_hand(true)
}

/// `{sum}` のどれか。
pub(super) fn any_of(p: &Bound, index: usize) -> Result<CardFilter, BuildError> {
    Ok(CardFilter::AnyOf(kinds(p, index)?.to_vec()))
}

pub(crate) fn kinds(p: &Bound, index: usize) -> Result<&[CardFilter], BuildError> {
    let SlotValue::Kinds(kinds) = p.slot(index)? else {
        return Err(BuildError::Unsupported(
            "{each} でも {sum} でもない変数を引いた",
        ));
    };
    Ok(kinds)
}

pub(crate) fn to(p: &Bound, index: usize) -> Result<(PokemonGroup, PokemonFilter), BuildError> {
    let SlotValue::To(group, filter) = p.slot(index)? else {
        return Err(BuildError::Unsupported("{to} ではない変数を引いた"));
    };
    Ok((*group, *filter))
}

/// 自分の `{field}`。プレイヤーにかける効果は、かけた側の場のポケモンだけが受ける。
pub(super) fn own_field(p: &Bound, index: usize) -> Result<Recipients, BuildError> {
    let SlotValue::Field(filter) = p.slot(index)? else {
        return Err(BuildError::Unsupported("{field} ではない変数を引いた"));
    };
    if filter.whose != Whose::Own {
        return Err(BuildError::Unsupported("自分のポケモンだけ"));
    }
    Ok(Recipients::Field(*filter))
}

/// 1 つの条件で表せる `{kind}`。
pub(crate) fn single_kind(p: &Bound, index: usize) -> Result<PokemonFilter, BuildError> {
    match p.kind(index)? {
        [filter] => Ok(*filter),
        kinds if *kinds == Stage::EVOLVED.map(PokemonFilter::OfStage) => {
            Ok(traits(PokemonTraits {
                evolved: true,
                ..PokemonTraits::default()
            }))
        }
        _ => Err(BuildError::Unsupported("1 つの条件で表せる種類だけ")),
    }
}

/// 自分の山札を見て `filter` を選び、`to` へ動かして、山札を切る。
fn search_each(kinds: &[CardFilter], vars: &mut Vars) -> Result<Piece, BuildError> {
    let kinds = kinds
        .iter()
        .map(|filter| Ok((filter.clone(), vars.fresh()?)))
        .collect::<Result<Vec<_>, BuildError>>()?;
    effect(Effect::search_deck_one_of_each_revealed(kinds))
}

/// 自分のトラッシュから選び、山札にもどして切る。もどさなければ切らない。
pub(crate) fn recycle(
    filter: CardFilter,
    count: u16,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    effect(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: CardSource::Zone {
                player: YOU,
                zone: CardZone::Discard,
            },
            filter,
            selection: up_to(count),
            store,
        },
        Effect::MoveCards {
            cards: store,
            to: Destination::DeckTop,
        },
        shuffle_if_any(YOU, store),
    ]))
}

fn take(filter: CardFilter, selection: Selection, vars: &mut Vars) -> Result<Piece, BuildError> {
    effect(Effect::take_cards(
        CardZone::Discard,
        filter,
        selection,
        Destination::Hand,
        vars.fresh()?,
    ))
}

/// 相手のポケモンを `count` 匹選び、それぞれにダメカンをのせる。
fn counters_on_each(
    from: PokemonGroup,
    count: u16,
    counters: u16,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    effect(Effect::seq([
        choose_pokemon(from, PokemonFilter::Any, count, store),
        Effect::PlaceDamageCounters {
            target: Target::Chosen(store),
            count: Expr::Const(counters),
        },
    ]))
}

/// 対象の HP を、すべて回復する。
pub(crate) fn heal_all(target: Target) -> Effect {
    Effect::Heal {
        target,
        amount: mul(Expr::DamageCounters(target), 10),
    }
}

/// 自分の場の `filter` のポケモンを 1 匹選び、付いているカードごと手札にもどす。
fn return_to_hand(filter: PokemonFilter, vars: &mut Vars) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    effect(Effect::seq([
        choose_pokemon(PokemonGroup::Field(YOU), filter, 1, store),
        Effect::MoveCards {
            cards: store,
            to: Destination::Hand,
        },
    ]))
}

/// 特性とトレーナーズだけが使う句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    // --- 山札を見て選ぶ ---
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| look_to_hand(p, exactly(p.n(1)?), p.cards(0)?, v),
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、相手に見せて、手札に加える。",
        build: |p, v| look_to_hand(p, Selection::AnyNumber, p.cards(0)?, v),
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| look_to_hand(p, up_to(p.n(1)?), any_of(p, 0)?, v),
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を下から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let selection = exactly(p.n(1)?);
            look(DeckEnd::Bottom, p.n(0)?, p.cards(0)?, selection, v)?.into_hand(true)
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。",
        build: |p, v| {
            let selection = exactly(p.n(1)?);
            look(DeckEnd::Top, p.n(0)?, CardFilter::Any, selection, v)?.into_hand(false)
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中からカードを{n}枚まで選び、手札に加える。",
        build: |p, v| {
            let selection = up_to(p.n(1)?);
            look(DeckEnd::Top, p.n(0)?, CardFilter::Any, selection, v)?.into_hand(false)
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、どちらか{n}枚を選び、手札に加える。",
        build: |p, v| {
            if (p.n(0)?, p.n(1)?) != (2, 1) {
                return Err(BuildError::Unsupported("「どちらか」は 2 枚から 1 枚だけ"));
            }
            look(DeckEnd::Top, 2, CardFilter::Any, exactly(1), v)?.into_hand(false)
        },
        follow: Follow::Rest,
    },
    // つける先がいなければ、山札を見ずに終える（公式 Q&A のエレキジェネレーター）。
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let filter = energy_filter(p, 0)?;
            look(DeckEnd::Top, p.n(0)?, filter, Selection::AnyNumber, v)?.attach_freely(
                PokemonGroup::Field(YOU),
                PokemonFilter::Any,
                v,
            )
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、{to}に好きなようにつける。",
        build: |p, v| {
            let filter = energy_filter(p, 0)?;
            let (group, among) = to(p, 1)?;
            look(DeckEnd::Top, p.n(0)?, filter, Selection::AnyNumber, v)?
                .attach_freely(group, among, v)
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を{n}枚まで選び、{to}に好きなようにつける。",
        build: |p, v| {
            let filter = energy_filter(p, 0)?;
            let (group, among) = to(p, 1)?;
            look(DeckEnd::Top, p.n(0)?, filter, up_to(p.n(1)?), v)?.attach_freely(group, among, v)
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、自分のポケモンにつける。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let looked = look(DeckEnd::Top, p.n(0)?, energy_filter(p, 0)?, exactly(1), v)?;
            let chosen = looked.chosen;
            looked.then(attach_to_one_of(
                chosen,
                PokemonGroup::Field(YOU),
                PokemonFilter::Any,
                v,
            )?)
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、このポケモンにつける。",
        build: |p, v| {
            let selection = exactly(p.n(1)?);
            let looked = look(DeckEnd::Top, p.n(0)?, energy_filter(p, 0)?, selection, v)?;
            let cards = looked.chosen;
            looked.then(Effect::AttachEnergy {
                cards,
                to: Target::This,
            })
        },
        follow: Follow::Rest,
    },
    // --- 山札から選ぶ ---
    Phrase {
        key: "自分の山札から、HPが「{n}」以下の{cards}を{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| search_small(p, exactly(p.n(1)?), Destination::Hand, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から、HPが「{n}」以下の{cards}を{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| search_small(p, up_to(p.n(1)?), Destination::Hand, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から、HPが「{n}」以下のたねポケモンを{n}枚まで選び、ベンチに出す。",
        build: |p, v| {
            let hp = CardFilter::HpAtMost(Hp(p.n(0)?));
            effect(Effect::search_deck(
                CardFilter::BasicPokemon.and(hp),
                up_to(p.n(1)?),
                Destination::Bench,
                v.fresh()?,
            ))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、トラッシュする。",
        build: |p, v| super::search(p, up_to(p.n(0)?), Destination::Discard, false, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。",
        build: |p, v| search_each(kinds(p, 0)?, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{each}をそれぞれ1枚ずつ選び、相手に見せて、手札に加える。",
        build: |p, v| search_each(kinds(p, 0)?, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| {
            effect(Effect::search_deck_revealed(
                any_of(p, 0)?,
                up_to(p.n(0)?),
                Destination::Hand,
                v.fresh()?,
            ))
        },
        follow: Follow::Shuffle,
    },
    // --- トラッシュから選ぶ ---
    Phrase {
        key: "自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| take(any_of(p, 0)?, up_to(p.n(0)?), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。",
        build: |p, v| recycle(p.cards(0)?, p.n(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、山札にもどして切る。",
        build: |p, v| recycle(any_of(p, 0)?, p.n(0)?, v),
        follow: Follow::Nothing,
    },
    // 山札から選ぶ枚数が足りなければ、つけるポケモンを選ぶ。
    Phrase {
        key: "名前に「タイレーツ」とつく自分のベンチポケモン全員に、山札から{cards}を1枚ずつつける。",
        build: |p, v| {
            let falinks = PokemonFilter::NameContains(name_part("タイレーツ")?);
            let (group, energy) = (PokemonGroup::Bench(YOU), energy_filter(p, 0)?);
            let attach = attach_one_to_each(own_deck(), energy, group, falinks, v)?;
            effect(Effect::when(
                Cond::has_pokemon(group, falinks),
                super::shuffled(attach),
            ))
        },
        follow: Follow::Shuffle,
    },
    // --- 引く ---
    Phrase {
        key: "さらに{n}枚引く。",
        build: |p, _| effect(draw(YOU, Expr::Const(p.n(0)?))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "引く枚数は{n}枚になる。",
        build: |p, _| Ok(Piece::DrawInstead(p.n(0)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{n}枚になるように引く。",
        build: |p, _| Ok(Piece::DrawUpToInstead(p.n(0)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}ぶん、自分の山札を引く。",
        build: |p, _| effect(draw(YOU, p.count(0)?.expr(&p.params)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}ぶん、山札を引く。",
        build: |p, _| effect(draw(YOU, p.count(0)?.expr(&p.params)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手は山札を{n}枚引く。",
        build: |p, _| effect(draw(OPPONENT, Expr::Const(p.n(0)?))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのプレイヤーは、それぞれ山札を{n}枚引く。",
        build: |p, _| {
            let count = p.n(0)?;
            both(|player| draw(player, Expr::Const(count)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "それぞれ山札を{n}枚引く。",
        build: |p, _| {
            let count = p.n(0)?;
            both(|player| draw(player, Expr::Const(count)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "それぞれ自分のサイドの残り枚数ぶん、山札を引く。",
        build: |_, _| both(|player| draw(player, Expr::PrizesRemaining(player))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分は{n}枚、相手は{n}枚、山札を引く。",
        build: |p, _| {
            effect(Effect::seq([
                draw(YOU, Expr::Const(p.n(0)?)),
                draw(OPPONENT, Expr::Const(p.n(1)?)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "コインを1回投げ、オモテなら{n}枚、ウラなら{n}枚、山札を引く。",
        build: |p, v| {
            let coin = v.fresh()?;
            let heads = mul(Expr::Heads(coin), p.n(0)?);
            let tails = mul(Expr::Tails(coin), p.n(1)?);
            effect(Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: Flips::Times(Expr::Const(1)),
                    store: coin,
                },
                draw(YOU, Expr::Add(Box::new(heads), Box::new(tails))),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 手札 ---
    Phrase {
        key: "相手は相手自身の手札をすべて山札にもどして切る。",
        build: |_, _| effect(Effect::ShuffleHandIntoDeck { player: OPPONENT }),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。",
        build: |_, _| both(|player| Effect::ShuffleHandIntoDeck { player }),
        follow: Follow::Nothing,
    },
    // もどす手札が無ければ行えたことにならない（公式 Q&A のナンジャモ）。
    Phrase {
        key: "自分の手札をすべてウラにして切り、山札の下にもどす。",
        build: |_, v| effect(Effect::seq(hide(hand_of(YOU), v.fresh()?))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手は相手自身の手札をすべてウラにして切り、山札の下にもどす。",
        build: |_, v| effect(Effect::seq(hide(hand_of(OPPONENT), v.fresh()?))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。",
        build: |_, v| {
            let mine = hide(hand_of(YOU), v.fresh()?);
            let theirs = hide(hand_of(OPPONENT), v.fresh()?);
            effect(Effect::seq(mine.into_iter().chain(theirs)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中から{cards}を{n}枚選び、相手の山札の下にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let bottom = Destination::DeckBottom;
            effect(move_chosen(
                hand_of(OPPONENT),
                p.cards(0)?,
                exactly(1),
                bottom,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中にある{cards}の枚数ぶん、自分の山札を引く。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                look_at_hand(store),
                draw(YOU, Expr::CountOf(store, p.cards(0)?)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中にある{cards}の枚数×{n}枚ぶん、自分の山札を引く。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                look_at_hand(store),
                draw(YOU, mul(Expr::CountOf(store, p.cards(0)?), p.n(0)?)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から{cards}を{n}枚までトラッシュし、その枚数×{n}枚ぶん、山札を引く。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: p.cards(0)?,
                    selection: up_to(p.n(0)?),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Discard,
                },
                draw(YOU, mul(Expr::Count(store), p.n(1)?)),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- エネルギー ---
    // つけられるだけつける。エネルギーが足りなければ、つけるポケモンを選ぶ（公式 Q&A のリブートポッド）。
    Phrase {
        key: "自分の{kind}全員に、トラッシュから{cards}を1枚ずつつける。",
        build: |p, v| {
            let from = CardSource::Zone {
                player: YOU,
                zone: CardZone::Discard,
            };
            let (group, among) = (PokemonGroup::Field(YOU), single_kind(p, 0)?);
            effect(attach_one_to_each(
                from,
                energy_filter(p, 1)?,
                group,
                among,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: attachable(CardZone::Hand, energy_filter(p, 0)?),
                    selection: up_to(p.n(0)?),
                    store,
                },
                Effect::AttachEnergy {
                    cards: store,
                    to: Target::This,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から{cards}を{n}枚選び、バトルポケモンにつける。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: attachable(CardZone::Hand, energy_filter(p, 0)?),
                    selection: exactly(p.n(0)?),
                    store,
                },
                Effect::AttachEnergy {
                    cards: store,
                    to: Target::Active(YOU),
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{pile}から{cards}を{n}枚選び、{to}につける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (group, among) = to(p, 2)?;
            effect(attach_chosen_among(
                pile(p)?,
                energy_filter(p, 1)?,
                exactly(1),
                group,
                among,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{pile}から{cards}を{n}枚まで選び、{to}{n}匹につける。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let (group, among) = to(p, 2)?;
            effect(attach_chosen_among(
                pile(p)?,
                energy_filter(p, 1)?,
                up_to(p.n(0)?),
                group,
                among,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{pile}から{cards}を{n}枚まで選び、{to}に好きなようにつける。",
        build: |p, v| {
            let (group, among) = to(p, 2)?;
            let (chosen, one, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            effect(Effect::when(
                Cond::has_pokemon(group, among),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: YOU,
                        from: pile(p)?,
                        filter: attachable(p.pile(0)?, energy_filter(p, 1)?),
                        selection: up_to(p.n(0)?),
                        store: chosen,
                    },
                    Effect::attach_freely_among(chosen, group, among, one, pokemon),
                ]),
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let filter = energy_filter(p, 0)?;
            effect(Effect::move_energy(filter, v.fresh()?, v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    // 1 枚だけ選んだら、それを手札に加える。選んだカードは、動かすまで山札にある。
    Phrase {
        key: "自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、相手に見せて、どちらか1枚を手札に加え、残りのエネルギーを自分のポケモンにつける。",
        build: |_, v| {
            let (energies, moved) = (v.fresh()?, v.fresh()?);
            let one_or_all = Effect::If {
                cond: Cond::Compare(Expr::Count(energies), Cmp::Ge, Expr::Const(2)),
                then: Box::new(Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Looked(energies),
                    filter: CardFilter::Any,
                    selection: exactly(1),
                    store: moved,
                }),
                otherwise: Some(Box::new(Effect::CollectCards {
                    from: CardSource::Looked(energies),
                    filter: CardFilter::Any,
                    store: moved,
                })),
            };
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: own_deck(),
                    filter: CardFilter::BasicEnergy.and(CardFilter::DifferentTypeFromPicked),
                    selection: up_to(2),
                    store: energies,
                },
                Effect::Reveal { cards: energies },
                one_or_all,
                Effect::MoveCardsRevealed {
                    cards: moved,
                    to: Destination::Hand,
                },
                Effect::CollectCards {
                    from: CardSource::Looked(energies),
                    filter: CardFilter::Any,
                    store: moved,
                },
                attach_to_one_of(moved, PokemonGroup::Field(YOU), PokemonFilter::Any, v)?,
                Effect::ShuffleDeck { player: YOU },
            ]))
        },
        follow: Follow::Shuffle,
    },
    // （）の制限は、選ぶ元の条件が持つ。
    Phrase {
        key: "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。",
        build: |_, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: CardFilter::SkipsStage1,
                    selection: exactly(1),
                    store: card,
                },
                choose_pokemon(
                    PokemonGroup::Field(YOU),
                    PokemonFilter::SkipsStage1Into(card),
                    1,
                    pokemon,
                ),
                Effect::Evolve { card, pokemon },
            ]))
        },
        follow: Follow::RequiredNote("（最初の自分の番や、出したばかりのポケモンには使えない。）"),
    },
    // 手札から選ぶので、「進化させたとき」の特性を使える。時期の制限は書かれていない（公式 Q&A の
    // ボクレー「うらみしんか」：出したばかりでも進化できる）。
    Phrase {
        key: "このポケモンから進化するカードを、自分の手札から{n}枚選び、このポケモンにのせて進化させる。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(evolve_this(CardZone::Hand, v)?)
        },
        follow: Follow::Nothing,
    },
    // 進化しても同じポケモン。
    Phrase {
        key: "進化させたポケモンに、ダメカンを{n}個のせる。",
        build: |p, _| {
            effect(Effect::PlaceDamageCounters {
                target: Target::This,
                count: Expr::Const(p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモン{n}匹から進化するカード（特性を持つポケモンをのぞく）を、自分の山札から{n}枚選び、そのポケモンにのせて進化させる。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            only_one(p.n(1)?)?;
            let evolve =
                evolve_own_field(|filter| filter.except(CardFilter::PokemonWithAbility), v)?;
            effect(super::shuffled(evolve))
        },
        follow: Follow::ShuffleThenNote(
            "（対戦準備で出したポケモンや、この番出したばかりのポケモンにも使える。）",
        ),
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、{to}{n}匹につける。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let (group, among) = to(p, 1)?;
            let filter = energy_filter(p, 0)?;
            let attach = attach_chosen_among(own_deck(), filter, up_to(p.n(0)?), group, among, v)?;
            effect(super::shuffled_if_attached(attach))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "相手の場のポケモンについているエネルギーを{n}個選び、相手の手札にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let from = CardSource::Attached(Target::Field(OPPONENT));
            let hand = Destination::Hand;
            effect(move_chosen(from, CardFilter::Any, units(1), hand, v)?)
        },
        follow: Follow::Nothing,
    },
    // ワザの効果でベンチに入れ替わってからきぜつすることがあるので、このポケモンを除く。
    Phrase {
        key: "このポケモンについている{energy}を{n}枚まで選び、ベンチポケモン{n}匹につけ替える。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let energy = v.fresh()?;
            let bench = PokemonGroup::Bench(YOU);
            let benched = Expr::PokemonCount(Target::Bench(YOU));
            let another = Cond::Or(vec![
                Cond::And(vec![
                    Cond::IsActive(Target::This),
                    Cond::has_pokemon(bench, PokemonFilter::Any),
                ]),
                Cond::Compare(benched, Cmp::Ge, Expr::Const(2)),
            ]);
            effect(Effect::when(
                another,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: YOU,
                        from: CardSource::Attached(Target::This),
                        filter: p.cards(0)?,
                        selection: up_to(p.n(0)?),
                        store: energy,
                    },
                    attach_to_one_of(energy, bench, PokemonFilter::Other(energy), v)?,
                ]),
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分はコインを{n}回投げる。",
        build: |p, _| {
            only_one(p.n(0)?)?;
            Ok(Piece::Flip)
        },
        follow: Follow::Nothing,
    },
    // のせ替える数は、1 から {n} までを選ぶ。
    Phrase {
        key: "自分の場のポケモン1匹にのっているダメカンを{n}個まで選び、相手の場のポケモン1匹にのせ替える。",
        build: |p, v| {
            let up_to = u8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("ダメカンの数が多すぎる"))?;
            effect(Effect::move_damage_counters(
                PokemonGroup::Field(YOU),
                PokemonGroup::Field(OPPONENT),
                up_to,
                [v.fresh()?, v.fresh()?, v.fresh()?],
            ))
        },
        follow: Follow::Nothing,
    },
    // 「別のポケモン」がいなければ、のせ替えられない。
    Phrase {
        key: "自分の場の{kind}にのっているダメカンを{n}個選び、自分の別のポケモンにのせ替える。",
        build: |p, v| {
            let (from, removed, to) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let another = Cond::Compare(
                Expr::PokemonCount(Target::Field(YOU)),
                Cmp::Ge,
                Expr::Const(2),
            );
            effect(Effect::when(
                another,
                Effect::seq([
                    choose_pokemon(field, PokemonFilter::DamagedWithTag(p.tag(0)?), 1, from),
                    Effect::RemoveDamageCounters {
                        target: Target::Chosen(from),
                        count: Expr::Const(p.n(0)?),
                        store: removed,
                    },
                    choose_pokemon(field, PokemonFilter::Other(from), 1, to),
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(to),
                        count: Expr::Count(removed),
                    },
                ]),
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンについている{energy}を{n}個選び、バトルポケモンにつけ替える。",
        build: |p, v| effect(move_to_active(p, units(p.n(0)?), v)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンについている{energy}を{n}個まで選び、バトルポケモンにつけ替える。",
        build: |p, v| {
            effect(move_to_active(
                p,
                Selection::UpToUnits(Expr::Const(p.n(0)?)),
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンについている{energy}を好きなだけ選び、バトルポケモンにつけ替える。",
        build: |p, v| effect(move_to_active(p, Selection::AnyNumber, v)?),
        follow: Follow::Nothing,
    },
    // このポケモンについているエネルギーは、つけ替えられないので選べない。
    Phrase {
        key: "自分の場のポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::FieldExceptThis(YOU)),
                    filter: p.cards(0)?,
                    selection: Selection::AnyNumber,
                    store,
                },
                Effect::AttachEnergy {
                    cards: store,
                    to: Target::This,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。",
        build: |p, v| {
            let from = CardSource::Attached(Target::Field(OPPONENT));
            let discard = Destination::Discard;
            effect(move_chosen(from, p.cards(0)?, units(p.n(0)?), discard, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンについているエネルギーを{n}個選び、相手の山札の上にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let from = CardSource::Attached(Target::Active(OPPONENT));
            let top = Destination::DeckTop;
            effect(move_chosen(from, CardFilter::Any, units(1), top, v)?)
        },
        follow: Follow::Nothing,
    },
    // --- 回復、ダメカン ---
    // 回復する効果では、ダメカンののっていないポケモンを選ばせない（上級ガイド p.27）。
    Phrase {
        key: "{who}のHPを、すべて回復する。",
        build: |p, v| {
            let who = p.who(0)?;
            if who.is_group() {
                return Err(BuildError::Unsupported("1 匹のときだけ"));
            }
            effect(on_who(who, PokemonFilter::Damaged, v, heal_all)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の「メガシンカex」{n}匹のHPを、すべて回復する。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let filter = PokemonFilter::DamagedWithTag(ptcg_engine::CardTag::MegaEx);
            let store = v.fresh()?;
            v.pokemon = Some(store);
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), filter, 1, store),
                heal_all(Target::Chosen(store)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のバトル場の{kind}のHPを「{n}」回復する。",
        build: |p, _| {
            effect(Effect::when(
                crate::slot::has_kind(PokemonGroup::Active(YOU), p.kind(0)?),
                Effect::Heal {
                    target: Target::Active(YOU),
                    amount: Expr::Const(p.n(0)?),
                },
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "つけたポケモンのHPを「{n}」回復する。",
        build: |p, v| {
            effect(Effect::Heal {
                target: v.chosen_pokemon()?,
                amount: Expr::Const(p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "回復したポケモンについているエネルギーを、すべて手札にもどす。",
        build: |_, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(v.chosen_pokemon()?),
                    filter: CardFilter::Any,
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Hand,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            effect(Effect::PlaceDamageCounters {
                target: Target::This,
                count: Expr::Const(p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            effect(Effect::PlaceDamageCounters {
                target: Target::Active(OPPONENT),
                count: Expr::Const(p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のポケモン{n}匹に、それぞれダメカンを{n}個のせる。",
        build: |p, v| counters_on_each(PokemonGroup::Field(OPPONENT), p.n(0)?, p.n(1)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹に、それぞれダメカンを{n}個のせる。",
        build: |p, v| counters_on_each(PokemonGroup::Bench(OPPONENT), p.n(0)?, p.n(1)?, v),
        follow: Follow::Nothing,
    },
    // --- 場のポケモン ---
    // どちらかにいなければ使えない（公式 Q&A のロケット団のサカキ）。
    Phrase {
        key: "自分のバトル場の{kind}を、ベンチの{kind}と入れ替える。",
        build: |p, v| {
            let with = v.fresh()?;
            effect(Effect::when(
                Cond::has_pokemon(PokemonGroup::Active(YOU), PokemonFilter::WithTag(p.tag(0)?)),
                Effect::seq([
                    choose_pokemon(
                        PokemonGroup::Bench(YOU),
                        PokemonFilter::WithTag(p.tag(1)?),
                        1,
                        with,
                    ),
                    Effect::Switch {
                        player: YOU,
                        with,
                        receiver: SwitchReceiver::Active,
                    },
                ]),
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_, v| effect(Effect::switch_own_active(v.fresh()?)),
        follow: Follow::Nothing,
    },
    // ベンチにいるこのポケモンを出す。効果を受けるのはこのポケモン（上級ガイド p.25〜26）。
    Phrase {
        key: "このポケモンをバトルポケモンと入れ替える。",
        build: |_, v| {
            let this = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                Effect::Switch {
                    player: YOU,
                    with: this,
                    receiver: SwitchReceiver::Benched,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。",
        build: |_, v| effect(Effect::switch_opponent_active(v.fresh()?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチの{kind}を{n}匹選び、バトルポケモンと入れ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let with = v.fresh()?;
            let bench = PokemonGroup::Bench(OPPONENT);
            effect(Effect::seq([
                choose_pokemon(bench, single_kind(p, 0)?, 1, with),
                Effect::Switch {
                    player: OPPONENT,
                    with,
                    receiver: SwitchReceiver::Benched,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            return_to_hand(PokemonFilter::Any, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場の{kind}を{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            return_to_hand(single_kind(p, 0)?, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |_, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Discard,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 期間つきの効果。プレイヤーが受けるので、あとから場に出たポケモンにも働く ---
    Phrase {
        key: "この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: own_field(p, 0)?,
                effect: ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?),
                duration: Duration::ThisTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    // 使ったあとにバトル場に出たポケモンのワザにも働く（公式 Q&A のブライア）。
    Phrase {
        key: "この番、{field}が使うワザのダメージで、相手のバトルポケモンがきぜつしたなら、サイドを{n}枚多くとる。",
        build: |p, _| {
            let count = u8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("サイドの枚数が多すぎる"))?;
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: own_field(p, 0)?,
                effect: ContinuousEffect::MorePrizes {
                    count,
                    from: PrizeSource::Active,
                },
                duration: Duration::ThisTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "この番、{field}が使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+{n}」される。",
        build: |p, _| {
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: own_field(p, 0)?,
                effect: ContinuousEffect::DamageToOpponentsActiveWithTag {
                    amount: p.params.signed(0)?,
                    tag: ptcg_engine::CardTag::Ex,
                },
                duration: Duration::ThisTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、{field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p, _| {
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: own_field(p, 0)?,
                effect: ContinuousEffect::DamageTaken {
                    amount: -p.params.signed(0)?,
                    when: DamageCondition::OpponentsPokemon,
                },
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
        },
        follow: Follow::RequiredNote("（新しく場に出したポケモンもふくむ。）"),
    },
];

/// `from` から選んだ `energy` を、`group` の `among` のポケモンに 1 枚ずつつける。
pub(crate) fn attach_one_to_each(
    from: CardSource,
    energy: CardFilter,
    group: PokemonGroup,
    among: PokemonFilter,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (cards, pokemon) = (vars.fresh()?, vars.fresh()?);
    let count = Expr::PokemonMatching {
        from: group,
        filter: among,
    };
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from,
            filter: energy,
            selection: Selection::Exactly(count),
            store: cards,
        },
        Effect::ChoosePokemon {
            chooser: YOU,
            from: group,
            filter: among,
            selection: Selection::Exactly(Expr::Count(cards)),
            store: pokemon,
        },
        Effect::AttachEnergyToEach { cards, to: pokemon },
    ]))
}

fn pile(p: &Bound) -> Result<CardSource, BuildError> {
    Ok(CardSource::Zone {
        player: YOU,
        zone: p.pile(0)?,
    })
}

/// 自分のベンチポケモンについている `{energy}` を、バトルポケモンにつけ替える。
fn move_to_active(p: &Bound, selection: Selection, vars: &mut Vars) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: CardSource::Attached(Target::Bench(YOU)),
            filter: p.cards(0)?,
            selection,
            store,
        },
        Effect::AttachEnergy {
            cards: store,
            to: Target::Active(YOU),
        },
    ]))
}

/// 最大 HP を絞って山札から選ぶ。
fn search_small(
    p: &Bound,
    selection: Selection,
    to: Destination,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let filter = p.cards(0)?.and(CardFilter::HpAtMost(Hp(p.n(0)?)));
    effect(Effect::search_deck_revealed(
        filter,
        selection,
        to,
        vars.fresh()?,
    ))
}

/// 「」の名前のカードを選ぶ句の型。「」には「「基本草エネルギー」」のような種類も書かれるので、
/// `{cards}` の言い回しにある言葉はカードの名前として読まない。名前のカードが無ければ組み立てない。
pub(crate) const NAMED: &[Phrase] = &[
    Phrase {
        key: "自分の山札から「{card_name}」を{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| search_named(p, exactly(p.n(0)?), v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| search_named(p, up_to(p.n(0)?), v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分のトラッシュから「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let named = CardFilter::SameName(p.params.card(0)?);
            take(named, up_to(p.n(0)?), v)
        },
        follow: Follow::Nothing,
    },
];

fn search_named(p: &Bound, selection: Selection, vars: &mut Vars) -> Result<Piece, BuildError> {
    effect(Effect::search_deck_revealed(
        CardFilter::SameName(p.params.card(0)?),
        selection,
        Destination::Hand,
        vars.fresh()?,
    ))
}

/// ワザの、「」の名前のカードを数える句の型。[`NAMED`] と同じく、種類の言葉は名前として読まない。
pub(crate) const ATTACK_NAMED: &[Phrase] = &[Phrase {
    key: "自分のトラッシュにある「{card_name}」の枚数×{n}ダメージ追加。",
    build: |p, _| {
        let named = Expr::CardsMatching {
            from: CardSource::Zone {
                player: YOU,
                zone: CardZone::Discard,
            },
            filter: CardFilter::SameName(p.params.card(0)?),
        };
        Ok(Piece::Damage {
            first: None,
            parts: Box::new(bonus_damage(mul(named, p.n(0)?))),
            may_choose_none: false,
        })
    },
    follow: Follow::Nothing,
}];

/// 「ワザのダメージを受けたとき」「きぜつしたとき」の効果だけが使う句の型。
pub(crate) const AGAINST_ATTACKER: &[Phrase] = &[
    Phrase {
        key: "ワザを使ったポケモンをきぜつさせる。",
        build: |_, _| {
            effect(Effect::KnockOut {
                target: Target::AttackUser,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            effect(Effect::PlaceDamageCounters {
                target: Target::AttackUser,
                count: Expr::Const(p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ワザを使ったポケモンを{condition}にする。",
        build: |p, _| effect(Effect::apply_condition(Target::AttackUser, condition(p)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ワザを使ったポケモンについているエネルギーを{n}個選び、相手の手札にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(move_chosen(
                CardSource::Attached(Target::AttackUser),
                CardFilter::Any,
                exactly(1),
                Destination::Hand,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ワザを使ったポケモンについているエネルギーを{n}個選び、トラッシュする。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(Effect::discard_energy(
                Target::AttackUser,
                units(1),
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
];

/// どうぐの、番の終わりの効果だけが使う句の型。「そのポケモン」はどうぐをつけているポケモン。
pub(crate) const ON_HOLDER: &[Phrase] = &[Phrase {
    key: "そのポケモンのHPを「{n}」回復する。",
    build: |p, _| {
        effect(Effect::Heal {
            target: Target::This,
            amount: Expr::Const(p.n(0)?),
        })
    },
    follow: Follow::Nothing,
}];

/// 特性とトレーナーズだけが使う条件の句の型。
pub(crate) const CONDITIONS: &[Condition] = &[
    Condition {
        key: "後攻プレイヤーの最初の番に使った",
        build: |_| Ok(Cond::SecondPlayersFirstTurn),
    },
    Condition {
        key: "このポケモンがバトル場にいる",
        build: |_| Ok(Cond::IsActive(Target::This)),
    },
    Condition {
        key: "このポケモンがベンチにいる",
        build: |_| Ok(not(Cond::IsActive(Target::This))),
    },
    Condition {
        key: "このポケモンにエネルギーがついている",
        build: |_| Ok(at_least_one(Expr::Energies(Target::This))),
    },
    Condition {
        key: "自分の場のポケモンにエネルギーが1枚もついていない",
        build: |_| Ok(not(at_least_one(Expr::Energies(Target::Field(YOU))))),
    },
    Condition {
        key: "前の相手の番に、自分のポケモンがきぜつしていた",
        build: |_| Ok(Cond::KnockedOutLastTurn(YOU)),
    },
    Condition {
        key: "自分のサイドの残り枚数が{n}枚",
        build: |p| {
            Ok(Cond::Compare(
                Expr::PrizesRemaining(YOU),
                Cmp::Eq,
                Expr::Const(p.n(0)?),
            ))
        },
    },
    Condition {
        key: "自分の場のポケモン全員が{kind}",
        build: |p| {
            let field = PokemonGroup::Field(YOU);
            Ok(Cond::Compare(
                crate::slot::count_kind(field, p.kind(0)?),
                Cmp::Eq,
                Expr::PokemonCount(Target::Field(YOU)),
            ))
        },
    },
];

/// `index` 番目の「」の名前のポケモンが、自分の場にいる。
pub(crate) fn in_play(p: &Bound, index: usize) -> Result<Cond, BuildError> {
    Ok(Cond::has_pokemon(
        PokemonGroup::Field(YOU),
        PokemonFilter::SameName(p.params.card(index)?),
    ))
}

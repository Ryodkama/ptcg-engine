//! 山札、手札、トラッシュのカードを動かす句の型のうち、#218 で足したもの。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cond, DeckEnd, Destination, Effect, Expr, Flips, Hp,
    PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, RetreatCost, Selection, Target, Var,
};

use super::usage::{draw, kinds, look};
use super::{
    Bound, BuildError, Follow, Phrase, Piece, Vars, at_least_one, attachable, discard_all, effect,
    energy_filter, exactly, flip, hand, hand_of, move_chosen, mul, only_one, own_deck, up_to,
};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// 自分のトラッシュから選んでベンチに出す。空きより多くは選ばせない（上級ガイド p.31）。
fn revive(filter: CardFilter, selection: Selection, vars: &mut Vars) -> Result<Piece, BuildError> {
    effect(Effect::take_cards(
        CardZone::Discard,
        filter,
        selection,
        Destination::Bench,
        vars.fresh()?,
    ))
}

/// ベンチに出す、ポケモンだけの `{cards}`。
fn pokemon(p: &Bound) -> Result<CardFilter, BuildError> {
    let filter = p.cards(0)?;
    if super::only_pokemon(&filter) {
        Ok(filter)
    } else {
        Err(BuildError::Unsupported("ベンチに出せるのはポケモンだけ"))
    }
}

/// 自分の山札から選んでベンチに出す。
fn call(filter: CardFilter, selection: Selection, vars: &mut Vars) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    effect(Effect::search_deck(
        filter,
        selection,
        Destination::Bench,
        store,
    ))
}

/// 「」の名前のどれか。
fn named(p: &Bound, count: usize) -> Result<CardFilter, BuildError> {
    let mut named = (0..count)
        .map(|index| Ok(CardFilter::SameName(p.params.card(index)?)))
        .collect::<Result<Vec<_>, BuildError>>()?;
    Ok(match (named.len(), named.pop()) {
        (1, Some(only)) => only,
        (_, last) => {
            named.extend(last);
            CardFilter::AnyOf(named)
        }
    })
}

/// 自分の山札から、初めの `count` 個の「」の名前のカードを好きなだけ選び、相手に見せて、手札に加える。
fn take_any_named(p: &Bound, count: usize, v: &mut Vars) -> Result<Piece, BuildError> {
    effect(Effect::search_deck_revealed(
        named(p, count)?,
        Selection::AnyNumber,
        Destination::Hand,
        v.fresh()?,
    ))
}

/// 相手の手札を見て、`filter` のポケモンを選び、相手のベンチに出す。相手のベンチに空きが無ければ見ない
/// （公式 Q&A のエリカの招待、バルジーナ「えものをねらう」）。`chosen` は選んだカードを入れる変数。
pub(crate) fn invite(filter: CardFilter, selection: Selection, chosen: Var) -> Effect {
    let room = Expr::BenchRoom(OPPONENT);
    Effect::when(
        super::at_least_one(room.clone()),
        Effect::seq([
            Effect::ChooseCards {
                chooser: YOU,
                from: hand_of(OPPONENT),
                filter: filter.and(CardFilter::CanBeBenched),
                selection: selection.at_most(room),
                store: chosen,
            },
            Effect::MoveCards {
                cards: chosen,
                to: Destination::Bench,
            },
        ]),
    )
}

/// `player` の山札を上から見て、自分が決めた順に山札の上にもどす。
pub(crate) fn rearrange(
    player: PlayerSpec,
    count: u16,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (looked, ordered) = (vars.fresh()?, vars.fresh()?);
    Ok(Effect::seq([
        Effect::LookAtDeckTop {
            player,
            count: Expr::Const(count),
            store: looked,
        },
        put_on_top(looked, ordered),
    ]))
}

/// `cards` のカードを、自分が決めた順に山札の上に置く。
pub(crate) fn put_on_top(cards: Var, ordered: Var) -> Effect {
    Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: CardSource::Looked(cards),
            filter: CardFilter::Any,
            selection: Selection::All,
            store: ordered,
        },
        Effect::MoveCards {
            cards: ordered,
            to: Destination::DeckTop,
        },
    ])
}

/// 自分の山札から好きなカードを選び、残りを切って、選んだカードを山札の上に置く。
fn stack_deck(count: u16, vars: &mut Vars) -> Result<Piece, BuildError> {
    let chosen = vars.fresh()?;
    let put = if count == 1 {
        Effect::MoveCards {
            cards: chosen,
            to: Destination::DeckTop,
        }
    } else {
        put_on_top(chosen, vars.fresh()?)
    };
    effect(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: own_deck(),
            filter: CardFilter::Any,
            selection: exactly(count),
            store: chosen,
        },
        Effect::ShuffleDeck { player: YOU },
        put,
    ]))
}

/// 相手が、手札が `count` 枚になるまで選んでトラッシュする。
fn discard_down_to(player: PlayerSpec, count: u16, vars: &mut Vars) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    let over = Expr::Sub(Box::new(hand(player)), Box::new(Expr::Const(count)));
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: player,
            from: hand_of(player),
            filter: CardFilter::Any,
            selection: Selection::Exactly(over),
            store,
        },
        Effect::MoveCards {
            cards: store,
            to: Destination::Discard,
        },
    ]))
}

/// `player` がコインを 1 回投げ、オモテなら `heads`、ウラなら `tails` だけ引く。
pub(crate) fn draw_by_coin(
    player: PlayerSpec,
    counts: [u16; 2],
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let coin = vars.fresh()?;
    Ok(Effect::seq([
        flip_once(player, coin),
        draw(player, by_coin(coin, counts)),
    ]))
}

fn flip_once(player: PlayerSpec, coin: Var) -> Effect {
    Effect::FlipCoins {
        player,
        flips: Flips::Times(Expr::Const(1)),
        store: coin,
    }
}

/// `coin` の 1 枚がオモテなら `heads`、ウラなら `tails`。
fn by_coin(coin: Var, [heads, tails]: [u16; 2]) -> Expr {
    Expr::Add(
        Box::new(mul(Expr::Heads(coin), heads)),
        Box::new(mul(Expr::Tails(coin), tails)),
    )
}

/// 2 つの種類のカードを、それぞれ `count` 枚まで選び、自分の `among` のポケモンに好きなようにつける。
fn attach_two_kinds(
    from: CardSource,
    filters: &[CardFilter],
    count: u16,
    among: PokemonFilter,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let mut chosen = Vec::new();
    for filter in filters {
        chosen.push((filter.clone(), vars.fresh()?));
    }
    let (one, pokemon) = (vars.fresh()?, vars.fresh()?);
    let choose = chosen.iter().map(|(filter, store)| Effect::ChooseCards {
        chooser: YOU,
        from,
        filter: filter.clone(),
        selection: up_to(count),
        store: *store,
    });
    let own = PokemonGroup::Field(YOU);
    let attach = chosen
        .iter()
        .map(|&(_, store)| Effect::attach_freely_among(store, own, among, one, pokemon));
    Ok(Effect::seq(choose.chain(attach)))
}

/// 句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    // --- ベンチに出す ---
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。",
        build: |p, v| revive(pokemon(p)?, exactly(p.n(0)?), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚まで選び、ベンチに出す。",
        build: |p, v| revive(pokemon(p)?, up_to(p.n(0)?), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから、HPが「{n}」以下のたねポケモンを{n}枚選び、ベンチに出す。",
        build: |p, v| {
            let small = CardFilter::BasicPokemon.and(CardFilter::HpAtMost(Hp(p.n(0)?)));
            revive(small, exactly(p.n(1)?), v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、ベンチに出す。",
        build: |p, v| {
            let filter = pokemon(p)?.and(CardFilter::CanBeBenched);
            let selection = Selection::AnyNumber.at_most(Expr::BenchRoom(YOU));
            look(DeckEnd::Top, p.n(0)?, filter, selection, v)?.onto_bench()
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "相手の手札を見て、その中から{cards}を{n}枚まで選び、相手のベンチに出す。",
        build: |p, v| effect(invite(pokemon(p)?, up_to(p.n(0)?), v.fresh()?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中から{cards}を好きなだけ選び、相手のベンチに出す。",
        build: |p, v| effect(invite(pokemon(p)?, Selection::AnyNumber, v.fresh()?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中から、HPが「{n}」以下のたねポケモンを{n}枚選び、相手のベンチに出す。",
        build: |p, v| {
            let small = CardFilter::BasicPokemon.and(CardFilter::HpAtMost(Hp(p.n(0)?)));
            effect(invite(small, exactly(p.n(1)?), v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    // --- 山札から選ぶ ---
    Phrase {
        key: "自分の山札からたねポケモンを{n}枚まで、または進化ポケモンを{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| {
            // 山札を見ながら 1 枚目を選び、たねポケモンなら続けて選ぶ。
            if (p.n(0)?, p.n(1)?) != (2, 1) {
                return Err(BuildError::Unsupported("2 枚までと 1 枚の組だけ"));
            }
            let (first, second) = (v.fresh()?, v.fresh()?);
            let take = |filter, store| {
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: YOU,
                        from: own_deck(),
                        filter,
                        selection: up_to(1),
                        store,
                    },
                    Effect::MoveCardsRevealed {
                        cards: store,
                        to: Destination::Hand,
                    },
                ])
            };
            let is_basic = super::at_least_one(Expr::CountOf(first, CardFilter::BasicPokemon));
            effect(super::shuffled(Effect::seq([
                take(CardFilter::Pokemon, first),
                Effect::when(is_basic, take(CardFilter::BasicPokemon, second)),
            ])))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から、にげるためのエネルギーが{n}個のポケモンを{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let retreat = u8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("エネルギーの個数が多すぎる"))?;
            effect(Effect::search_deck_revealed(
                CardFilter::RetreatCostIs(RetreatCost(retreat)),
                up_to(p.n(1)?),
                Destination::Hand,
                v.fresh()?,
            ))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の手札をすべてトラッシュし、自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let discard = discard_all(hand_of(YOU), CardFilter::Any, v.fresh()?);
            let kinds = kinds(p, 0)?
                .iter()
                .map(|filter| Ok((filter.clone(), v.fresh()?)))
                .collect::<Result<Vec<_>, BuildError>>()?;
            effect(Effect::seq([
                discard,
                Effect::search_deck_one_of_each_revealed(kinds),
            ]))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{each}を1枚ずつ選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let [first, others @ ..] = kinds(p, 0)? else {
                return Err(BuildError::Unsupported("種類が無い"));
            };
            let look = look(DeckEnd::Top, p.n(0)?, first.clone(), exactly(1), v)?;
            let from = CardSource::Looked(look.looked());
            let mut stores = vec![look.chosen()];
            let mut effects = Vec::new();
            for filter in others {
                let store = v.fresh()?;
                stores.push(store);
                effects.push(Effect::ChooseCards {
                    chooser: YOU,
                    from,
                    filter: filter.clone(),
                    selection: exactly(1),
                    store,
                });
            }
            effects.extend(stores.into_iter().map(|cards| Effect::MoveCardsRevealed {
                cards,
                to: Destination::Hand,
            }));
            look.then(Effect::seq(effects))
        },
        follow: Follow::Rest,
    },
    // --- オモテの数ぶんまで ---
    Phrase {
        key: "コインを{n}回投げ、オモテの数×{n}枚ぶんまで、自分の山札から基本エネルギーを選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(Expr::Const(p.n(0)?)), v)?;
            let selection = Selection::UpTo(mul(Expr::Heads(coins), p.n(1)?));
            let own = PokemonGroup::Field(YOU);
            let attach = attach_basics(CardZone::Deck, selection, own, v)?;
            effect(super::shuffled(Effect::seq([flip, attach])))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{each}をそれぞれ{n}枚まで選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let any = PokemonFilter::Any;
            let attach = attach_two_kinds(own_deck(), energies(p)?, p.n(0)?, any, v)?;
            effect(super::shuffled(attach))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の手札から{each}をそれぞれ{n}枚まで選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let any = PokemonFilter::Any;
            effect(attach_two_kinds(
                hand_of(YOU),
                energies(p)?,
                p.n(0)?,
                any,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    // 手札にエネルギーがあれば、必ず選ぶ（公式 Q&A のネイティオ「エナジーリープ」）。
    Phrase {
        key: "相手の手札を見て、その中から{cards}を{n}枚選び、相手のポケモンにつける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (chosen, pokemon) = (v.fresh()?, v.fresh()?);
            let attach = Effect::seq([
                Effect::ChooseReceiver {
                    energy: chosen,
                    from: PokemonGroup::Field(OPPONENT),
                    filter: PokemonFilter::Any,
                    store: pokemon,
                },
                Effect::AttachEnergy {
                    cards: chosen,
                    to: Target::Chosen(pokemon),
                },
            ]);
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(OPPONENT),
                    filter: attachable(CardZone::Hand, energy_filter(p, 0)?),
                    selection: exactly(1),
                    store: chosen,
                },
                Effect::when(at_least_one(Expr::Count(chosen)), attach),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 山札の上 ---
    // 選んだカードは切ったあとに置く。山札が 1 枚以下でも選べるだけ選ぶ。
    Phrase {
        key: "自分の山札から好きなカードを2枚選ぶ。",
        build: |_, v| stack_deck(2, v),
        follow: Follow::RequiredNote(
            "残りの山札を切り、選んだカードを好きな順番に入れ替えて、山札の上にもどす。",
        ),
    },
    Phrase {
        key: "自分の山札から好きなカードを1枚選ぶ。",
        build: |_, v| stack_deck(1, v),
        follow: Follow::RequiredNote("残りの山札を切り、選んだカードを山札の上にもどす。"),
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |p, v| effect(rearrange(YOU, p.n(0)?, v)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |p, v| effect(rearrange(OPPONENT, p.n(0)?, v)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分または相手の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |p, v| {
            let count = p.n(0)?;
            let options = vec![rearrange(YOU, count, v)?, rearrange(OPPONENT, count, v)?];
            effect(Effect::ChooseOne {
                chooser: YOU,
                options,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、もとにもどす。",
        build: |p, v| {
            let looked = v.fresh()?;
            v.looked = Some(looked);
            effect(Effect::LookAtDeckTop {
                player: YOU,
                count: Expr::Const(p.n(0)?),
                store: looked,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の山札を上から{n}枚見て、もとにもどす。",
        build: |p, v| {
            effect(Effect::LookAtDeckTop {
                player: OPPONENT,
                count: Expr::Const(p.n(0)?),
                store: v.fresh()?,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "そのカードをトラッシュする。",
        build: |_, v| {
            let looked = v
                .looked
                .ok_or(BuildError::Unsupported("前の文でカードを見ていない"))?;
            effect(Effect::MoveCards {
                cards: looked,
                to: Destination::Discard,
            })
        },
        follow: Follow::Nothing,
    },
    // 山札が足りなくても、あるだけトラッシュする（公式 Q&A のバクーダ「ふんか」）。
    Phrase {
        key: "おたがいの山札を上から1枚ずつトラッシュし、その中にある{cards}の枚数×{n}ダメージ追加。",
        build: |p, v| {
            let filter = p.cards(0)?;
            let stores = [(YOU, v.fresh()?), (OPPONENT, v.fresh()?)];
            let discard = stores.map(|(player, store)| Effect::DiscardDeckTop {
                player,
                count: Expr::Const(1),
                store,
            });
            let [own, opponents] =
                stores.map(|(_, store)| Box::new(Expr::CountOf(store, filter.clone())));
            let bonus = mul(Expr::Add(own, opponents), p.n(0)?);
            super::damage(
                Some(Effect::seq(discard)),
                ptcg_cards::parts::bonus_damage(bonus),
            )
        },
        follow: Follow::Nothing,
    },
    // --- 引く ---
    Phrase {
        key: "おたがいのプレイヤーは、それぞれコインを1回投げ、オモテなら{n}枚、ウラなら{n}枚、山札を引く。",
        build: |p, v| {
            let counts = [p.n(0)?, p.n(1)?];
            let coins = [(YOU, v.fresh()?), (OPPONENT, v.fresh()?)];
            // ワザの効果で使うと、おたがいのコインを合わせて投げなおせるので、先に両方を投げる（公式 Q&A の
            // ヤミラミ「みわくのひとみ」とイリマ）。
            let flips = coins.map(|(player, coin)| flip_once(player, coin));
            let draws = coins.map(|(player, coin)| draw(player, by_coin(coin, counts)));
            effect(Effect::seq(flips.into_iter().chain(draws)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手はのぞむなら、山札を{n}枚引く。",
        build: |p, _| {
            effect(Effect::Optional {
                chooser: OPPONENT,
                effect: Box::new(draw(OPPONENT, Expr::Const(p.n(0)?))),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札の枚数が、{count}と同じ枚数になるように、山札を引く。",
        build: |p, _| {
            let count = p.count(0)?.expr(&p.params)?;
            effect(draw(YOU, Expr::Sub(Box::new(count), Box::new(hand(YOU)))))
        },
        follow: Follow::Nothing,
    },
    // --- 手札 ---
    // もどすカードは相手に見せない。
    Phrase {
        key: "自分の手札を{n}枚選び、山札の下にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let hand = hand_of(YOU);
            let bottom = Destination::DeckBottom;
            effect(move_chosen(hand, CardFilter::Any, exactly(1), bottom, v)?)
        },
        follow: Follow::Nothing,
    },
    // 見つかれば 1 枚以上を選ぶ（公式 Q&A のビワ）。
    Phrase {
        key: "相手の手札を見て、その中から{cards}を{n}枚まで選び、トラッシュする。",
        build: |p, v| {
            effect(move_chosen(
                hand_of(OPPONENT),
                p.cards(0)?,
                up_to(p.n(0)?),
                Destination::Discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手は相手自身の手札を、{n}枚になるようにトラッシュする。",
        build: |p, v| effect(discard_down_to(OPPONENT, p.n(0)?, v)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このカードを使った番の終わりまで、自分のポケモン全員は、ワザが使えない。",
        build: |_, _| super::field::no_attacks(ptcg_engine::Duration::ThisTurn),
        follow: Follow::RequiredNote("（新しく場に出したポケモンもふくむ。）"),
    },
];

/// `{each}` のエネルギー。
fn energies(p: &Bound) -> Result<&[CardFilter], BuildError> {
    let kinds = kinds(p, 0)?;
    let basic = |filter: &CardFilter| matches!(filter, CardFilter::BasicEnergyOf(_));
    if kinds.iter().all(basic) {
        Ok(kinds)
    } else {
        Err(BuildError::Unsupported("つけられるのはエネルギーだけ"))
    }
}

/// `zone` から選んだ基本エネルギーを、`to` のポケモンに好きなようにつける。
fn attach_basics(
    zone: CardZone,
    selection: Selection,
    to: PokemonGroup,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (chosen, one, pokemon) = (vars.fresh()?, vars.fresh()?, vars.fresh()?);
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: CardSource::Zone { player: YOU, zone },
            filter: CardFilter::BasicEnergy,
            selection,
            store: chosen,
        },
        Effect::attach_freely(chosen, to, one, pokemon),
    ]))
}

/// 「」の名前のカードを指す句の型。
pub(crate) const NAMED: &[Phrase] = &[
    // 使っているカードは、使い終わるまでトラッシュに無い（公式 Q&A のダークトリニティ）。
    Phrase {
        key: "この「{card_name}」はトラッシュせず、手札にもどす。",
        build: |_, v| {
            let used = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Playing,
                    filter: CardFilter::Any,
                    store: used,
                },
                Effect::MoveCards {
                    cards: used,
                    to: Destination::Hand,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから「{card_name}」を{n}枚まで選び、ベンチに出す。",
        build: |p, v| revive(named(p, 1)?, up_to(p.n(0)?), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札から「{card_name}」を{n}枚まで選び、ベンチに出す。",
        build: |p, v| call(named(p, 1)?, up_to(p.n(0)?), v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から「{card_name}」または「{card_name}」を{n}枚選び、ベンチに出す。",
        build: |p, v| call(named(p, 2)?, exactly(p.n(0)?), v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の手札から{each}をそれぞれ{n}枚まで選び、自分の「{card_name}」または「{card_name}」に好きなようにつける。",
        build: |p, v| {
            let either = PokemonFilter::AllOf(PokemonTraits {
                name: Some(p.params.card(0)?),
                or_name: Some(p.params.card(1)?),
                ..PokemonTraits::default()
            });
            let attach = attach_two_kinds(hand_of(YOU), energies(p)?, p.n(0)?, either, v)?;
            let receivers = Cond::has_pokemon(PokemonGroup::Field(YOU), either);
            effect(Effect::when(receivers, attach))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札から「{card_name}」を好きなだけ選び、相手に見せて、手札に加える。",
        build: |p, v| take_any_named(p, 1, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から「{card_name}」「{card_name}」「{card_name}」「{card_name}」「{card_name}」を好きなだけ選び、相手に見せて、手札に加える。",
        build: |p, v| take_any_named(p, 5, v),
        follow: Follow::Shuffle,
    },
];

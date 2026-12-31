//! 場のポケモンとついているカードの句の型と、場の条件の句の型のうち、#218 で足したもの。

use ptcg_cards::parts::bonus_damage;
use ptcg_engine::{
    AttackerKind, BaseDamageChange, CardFilter, CardSource, CardZone, Cmp, Cond, ContinuousEffect,
    Destination, Duration, Effect, Expr, FieldFilter, FieldState, Hp, PlayerSpec, PokemonAction,
    PokemonFilter, PokemonGroup, PokemonTraits, Position, Recipients, Selection, SpecialCondition,
    Stage, SwitchReceiver, Target, Var, Whose,
};

use super::usage::{attach_one_to_each, heal_all, in_play, single_kind, to};
use super::{
    BENCH_NOTE, Bound, BuildError, Condition, Follow, Hit, Phrase, Piece, Vars, at_least_one,
    attach_chosen_among, choose_pokemon, condition, continuous, discard_all, discard_held, effect,
    energy_filter, exactly, lasting, move_chosen, mul, not, only_one, own_deck, shuffled,
    shuffled_if_attached, times, units, up_to,
};
use crate::slot::{Who, count_kind, has_kind, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// `filter` のうち、ダメカンがのっているもの。回復する効果で選べるポケモン（上級ガイド p.27）。
pub(super) fn damaged(filter: PokemonFilter) -> Result<PokemonFilter, BuildError> {
    let none = PokemonTraits {
        damaged: true,
        ..PokemonTraits::default()
    };
    Ok(match filter {
        PokemonFilter::Any => PokemonFilter::Damaged,
        PokemonFilter::WithTag(tag) => PokemonFilter::DamagedWithTag(tag),
        PokemonFilter::OfType(energy_type) => traits(PokemonTraits {
            energy_type: Some(energy_type),
            ..none
        }),
        PokemonFilter::OfStage(stage) => traits(PokemonTraits {
            stage: Some(stage),
            ..none
        }),
        PokemonFilter::AllOf(wanted) => traits(PokemonTraits {
            damaged: true,
            ..wanted
        }),
        PokemonFilter::Damaged | PokemonFilter::DamagedWithTag(_) => filter,
        PokemonFilter::Other(_)
        | PokemonFilter::SameName(_)
        | PokemonFilter::NameContains(_)
        | PokemonFilter::OtherWithTag(..)
        | PokemonFilter::OtherOfType(..)
        | PokemonFilter::SkipsStage1Into(_)
        | PokemonFilter::SkipsStage1AnyTimeInto(_)
        | PokemonFilter::EvolvesInto(..)
        | PokemonFilter::EvolvableOfStage(_)
        | PokemonFilter::Evolvable
        | PokemonFilter::EvolvableIntoTag(_)
        | PokemonFilter::BasicEvolvableIntoStage1
        | PokemonFilter::EvolvesIntoCard(_)
        | PokemonFilter::WithDamageCounters(_)
        | PokemonFilter::RemainingHpAtMost(_)
        | PokemonFilter::MaxHpIs(_)
        | PokemonFilter::DamagedOrInCondition
        | PokemonFilter::LeastRemainingHpExceptThis
        | PokemonFilter::Evolved
        | PokemonFilter::EvolvedOfType(_)
        | PokemonFilter::SharesTypeWithField(_)
        | PokemonFilter::SharesTypeWithActive(_)
        | PokemonFilter::WithToolOrSpecialEnergy
        | PokemonFilter::TakesTool(_)
        | PokemonFilter::WithSkill(_) => {
            return Err(BuildError::Unsupported("ダメカンの条件を足せない種類"));
        }
    })
}

/// `group` の `filter` のポケモン全員を集めて、`make` の効果を行う。
pub(super) fn on_all(
    group: PokemonGroup,
    filter: PokemonFilter,
    vars: &mut Vars,
    make: impl FnOnce(Target) -> Effect,
) -> Result<Effect, BuildError> {
    let all = vars.fresh()?;
    Ok(Effect::seq([
        Effect::CollectPokemonMatching {
            from: group,
            filter,
            store: all,
        },
        make(Target::Chosen(all)),
    ]))
}

/// `group` の `filter` のポケモンそれぞれについて、`make` の効果を行う。
pub(super) fn for_each(
    group: PokemonGroup,
    filter: PokemonFilter,
    vars: &mut Vars,
    make: impl FnOnce(Target, &mut Vars) -> Result<Effect, BuildError>,
) -> Result<Effect, BuildError> {
    let (all, each) = (vars.fresh()?, vars.fresh()?);
    let body = make(Target::Chosen(each), vars)?;
    Ok(Effect::seq([
        Effect::CollectPokemonMatching {
            from: group,
            filter,
            store: all,
        },
        Effect::ForEachPokemon {
            pokemon: all,
            each,
            body: Box::new(body),
        },
    ]))
}

pub(crate) fn place(target: Target, count: Expr) -> Effect {
    Effect::PlaceDamageCounters { target, count }
}

/// 残り HP が `hp` になるようにダメカンをのせる。もう `hp` 以下なら、のせない。
pub(crate) fn place_until(target: Target, hp: u16) -> Result<Effect, BuildError> {
    if !hp.is_multiple_of(10) {
        return Err(BuildError::Unsupported("残りHPが 10 の倍数でない"));
    }
    let left = Box::new(Expr::RemainingCounters(target));
    let over = Expr::Sub(left, Box::new(Expr::Const(hp / 10)));
    Ok(place(target, over))
}

/// 自分のベンチから選んだ 1 匹にのっているダメカンをすべて取り除き、`to` にのせる。のせる側だけが
/// 防がれる（上級ガイド p.28、公式 Q&A のキュウコン「きゅうびうつし」）。
fn move_all_counters(
    choose_receiver: Option<Effect>,
    receiver: Target,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (from, removed) = (vars.fresh()?, vars.fresh()?);
    let bench = PokemonGroup::Bench(YOU);
    let remove = Effect::RemoveDamageCounters {
        target: Target::Chosen(from),
        count: Expr::DamageCounters(Target::Chosen(from)),
        store: removed,
    };
    let steps = [choose_pokemon(bench, PokemonFilter::Any, 1, from)]
        .into_iter()
        .chain(choose_receiver)
        .chain([remove, place(receiver, Expr::Count(removed))]);
    Ok(Effect::seq(steps))
}

/// `from` から選んだエネルギーを、`group` の `among` から選んだ `most` 匹までに 1 枚ずつつける。
pub(crate) fn attach_one_to_up_to(
    from: CardSource,
    energy: CardFilter,
    group: PokemonGroup,
    among: PokemonFilter,
    most: u16,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    attach_one_to_chosen(from, energy, group, among, up_to(most), vars)
}

/// `from` から選んだエネルギーを、`group` の `among` から選んだポケモンに 1 枚ずつつける。先にポケモンを
/// 選ぶ（順番は公式の記述に無い）。
pub(super) fn attach_one_to_chosen(
    from: CardSource,
    energy: CardFilter,
    group: PokemonGroup,
    among: PokemonFilter,
    selection: Selection,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (pokemon, cards) = (vars.fresh()?, vars.fresh()?);
    Ok(Effect::when(
        Cond::has_pokemon(group, among),
        Effect::seq([
            Effect::ChoosePokemon {
                chooser: YOU,
                from: group,
                filter: among,
                selection,
                store: pokemon,
            },
            Effect::ChooseCards {
                chooser: YOU,
                from,
                filter: energy,
                selection: Selection::Exactly(Expr::Count(pokemon)),
                store: cards,
            },
            Effect::AttachEnergyToEach { cards, to: pokemon },
        ]),
    ))
}

pub(crate) fn own_discard() -> CardSource {
    CardSource::Zone {
        player: YOU,
        zone: CardZone::Discard,
    }
}

/// 相手のポケモンについている `from` のカードのうち `filter` のものを、すべてトラッシュする。
pub(crate) fn strip(target: Target, vars: &mut Vars) -> Result<Effect, BuildError> {
    let (tools, energies) = (vars.fresh()?, vars.fresh()?);
    Ok(Effect::seq([
        discard_all(CardSource::Tools(target), CardFilter::Any, tools),
        discard_all(CardSource::Attached(target), special_energy(), energies),
    ]))
}

/// 相手のポケモンについているエネルギーを 1 個選び、相手の `among` のポケモンにつけ替える。
pub(super) fn move_opponents_energy(
    from: Target,
    group: PokemonGroup,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (energy, to) = (vars.fresh()?, vars.fresh()?);
    Ok(Effect::when(
        at_least_one(Expr::PokemonCount(Target::Bench(OPPONENT))),
        Effect::seq([
            Effect::ChooseCards {
                chooser: YOU,
                from: CardSource::Attached(from),
                filter: CardFilter::Any,
                selection: units(1),
                store: energy,
            },
            Effect::when(
                at_least_one(Expr::Count(energy)),
                Effect::seq([
                    choose_pokemon(group, PokemonFilter::Other(energy), 1, to),
                    Effect::AttachEnergy {
                        cards: energy,
                        to: Target::Chosen(to),
                    },
                ]),
            ),
        ]),
    ))
}

/// 場のポケモンを、ついているカードごと動かす。
fn move_pokemon(pokemon: Var, to: Destination) -> Effect {
    Effect::MoveCards { cards: pokemon, to }
}

/// `player` のポケモンが、`duration` の間ワザを使えない。あとから場に出たポケモンもふくむ。
pub(super) fn no_attacks(duration: Duration) -> Result<Piece, BuildError> {
    effect(Effect::ApplyContinuousToPlayer {
        player: YOU,
        recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
        effect: ContinuousEffect::Cannot(PokemonAction::Attack),
        duration,
        per: None,
    })
}

fn attacker(p: &Bound) -> Result<AttackerKind, BuildError> {
    let crate::slot::SlotValue::Attacker(kind) = p.slot(0)? else {
        return Err(BuildError::Unsupported("{attacker} ではない変数を引いた"));
    };
    Ok(*kind)
}

/// 次の自分の番、このポケモンの「」のワザのダメージを変える。
fn change_attack_damage(p: &Bound, change: BaseDamageChange) -> Result<Piece, BuildError> {
    let attack = p.params.attack(0)?;
    let effect = ContinuousEffect::AttackDamage { attack, change };
    lasting(Target::This, effect, Duration::OwnNextTurn)
}

/// 「」の名前の自分のポケモンの数。
fn named_count(p: &Bound, group: PokemonGroup) -> Result<Expr, BuildError> {
    Ok(Expr::PokemonMatching {
        from: group,
        filter: PokemonFilter::SameName(p.params.card(0)?),
    })
}

/// 自分のベンチのポケモンを、`filter` で選んでバトルポケモンと入れ替える。
fn bring_up(filter: PokemonFilter, vars: &mut Vars) -> Result<Piece, BuildError> {
    let with = vars.fresh()?;
    effect(Effect::seq([
        choose_pokemon(PokemonGroup::Bench(YOU), filter, 1, with),
        Effect::Switch {
            player: YOU,
            with,
            receiver: SwitchReceiver::Benched,
        },
    ]))
}

/// 同時に回復して、「回復したポケモン」として覚える。
fn heal_kinds(
    group: PokemonGroup,
    kinds: &[PokemonFilter],
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let filter = match kinds {
        [only] => *only,
        // 先に回復したポケモンの特性で結果が変わるので、分けて回復しない（公式 Q&A のバウッツェルex と
        // ディンルーex、ユキノオー）。
        kinds if *kinds == Stage::EVOLVED.map(PokemonFilter::OfStage) => traits(PokemonTraits {
            evolved: true,
            ..PokemonTraits::default()
        }),
        _ => return Err(BuildError::Unsupported("一度に集められない種類")),
    };
    let all = vars.fresh()?;
    vars.healed = Some(all);
    // ダメカンの合計は、どの 1 匹の数よりも少なくない。
    effect(Effect::seq([
        Effect::CollectPokemonMatching {
            from: group,
            filter: damaged(filter)?,
            store: all,
        },
        heal_all(Target::Chosen(all)),
    ]))
}

/// 句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    // 受けた効果なので、ベンチにもどるか進化すれば消える（公式 Q&A のオーロット「のろいのねっこ」）。
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンは、手札から出すエネルギーをつけられない。",
        build: |_, _| {
            let forbid = ContinuousEffect::NoEnergyFromHand;
            lasting(
                Target::Active(OPPONENT),
                forbid,
                Duration::OpponentsNextTurn,
            )
        },
        follow: Follow::Nothing,
    },
    // --- ダメージ ---
    Phrase {
        key: "{held}を好きなだけトラッシュし、その枚数×{n}ダメージ追加。",
        build: |p, v| {
            let unit = p.n(0)?;
            let discarded = discard_held(p, Selection::AnyNumber, v)?;
            Ok(discarded.piece(|count| bonus_damage(mul(count, unit)), true))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のポケモン全員に対して、それぞれ1回ずつコインを投げ、オモテが出たポケモン全員に、それぞれ{n}ダメージ。",
        build: |p, v| {
            let (order, heads) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(OPPONENT);
            Ok(Piece::Hit(Hit {
                choose: Some(Effect::flip_coin_for_each(YOU, field, order, heads)),
                target: Target::Chosen(heads),
                amount: Expr::Const(p.n(0)?),
                without_printed: true,
            }))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    // --- ダメカン ---
    Phrase {
        key: "{who}に、それぞれダメカンを{n}個のせる。",
        build: |p, _| match p.who(0)? {
            who @ Who::Fixed(target) if who.is_group() => {
                effect(place(target, Expr::Const(p.n(0)?)))
            }
            Who::Fixed(_) | Who::ChooseOne(_) => {
                Err(BuildError::Unsupported("「それぞれ」は全員のときだけ"))
            }
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいの特性を持つポケモン（「{card_name}」をのぞく）全員に、それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let count = Expr::Const(p.n(0)?);
            let others = traits(PokemonTraits {
                with_ability: true,
                except_name: Some(p.params.card(0)?),
                ..PokemonTraits::default()
            });
            effect(on_all(PokemonGroup::BothFields, others, v, |all| {
                place(all, count)
            })?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のポケモン全員に、それぞれのっているダメカンの数が2倍になるように、ダメカンをのせる。",
        build: |_, v| {
            let field = PokemonGroup::Field(OPPONENT);
            effect(for_each(field, PokemonFilter::Damaged, v, |each, _| {
                Ok(place(each, Expr::DamageCounters(each)))
            })?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンの残りHPが「{n}」になるように、ダメカンをのせる。",
        build: |p, _| effect(place_until(Target::Active(OPPONENT), p.n(0)?)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンを{n}匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(move_all_counters(None, Target::Active(OPPONENT), v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンを{n}匹選び、選んだポケモンにのっているダメカンをすべて、相手のポケモン1匹にのせ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let to = v.fresh()?;
            let field = PokemonGroup::Field(OPPONENT);
            let choose = choose_pokemon(field, PokemonFilter::Any, 1, to);
            effect(move_all_counters(Some(choose), Target::Chosen(to), v)?)
        },
        follow: Follow::Nothing,
    },
    // このポケモン自身から選ぶと何も変わらないので、ほかのポケモンから選ぶ。
    Phrase {
        key: "自分の場のポケモンにのっているダメカンを{n}個選び、このポケモンにのせ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (from, removed) = (v.fresh()?, v.fresh()?);
            let others = traits(PokemonTraits {
                damaged: true,
                except_this: true,
                ..PokemonTraits::default()
            });
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), others, 1, from),
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(from),
                    count: Expr::Const(1),
                    store: removed,
                },
                place(Target::This, Expr::Count(removed)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "つけたポケモンにダメカンを{n}個のせる。",
        build: |p, v| effect(place(v.chosen_pokemon()?, Expr::Const(p.n(0)?))),
        follow: Follow::Nothing,
    },
    // --- 特殊状態 ---
    Phrase {
        key: "相手のバトルポケモンを{condition}と{condition}と{condition}にする。",
        build: |p, _| {
            let target = Target::Active(OPPONENT);
            let conditions = (0..3)
                .map(|i| Ok(Effect::apply_condition(target, p.params.condition(i)?)))
                .collect::<Result<Vec<_>, BuildError>>()?;
            effect(Effect::Seq(conditions))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのバトルポケモンを、それぞれ{condition}にする。",
        build: |p, _| {
            let condition = condition(p)?;
            super::usage::both(|player| Effect::apply_condition(Target::Active(player), condition))
        },
        follow: Follow::Nothing,
    },
    // 「相手のバトルポケモンが〜なら、」のあとにだけ置ける（NEEDS_CONDITION）。
    Phrase {
        key: "そのポケモンを{condition}にする。",
        build: |p, _| {
            effect(Effect::apply_condition(
                Target::Active(OPPONENT),
                condition(p)?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "新しいバトルポケモンを{condition}にする。",
        build: |p, _| effect(Effect::apply_condition(Target::Active(YOU), condition(p)?)),
        follow: Follow::Nothing,
    },
    // --- 回復 ---
    Phrase {
        key: "相手のバトルポケモンに与えたダメージぶん、このポケモンのHPを回復する。",
        build: |_, _| {
            effect(Effect::Heal {
                target: Target::This,
                amount: Expr::DamageDealt,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンのHPを「{n}」回復し、特殊状態もすべて回復する。",
        build: |p, _| {
            effect(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: Expr::Const(p.n(0)?),
                },
                Effect::RecoverConditions {
                    target: Target::This,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の{kind}全員のHPを、それぞれ「{n}」回復する。",
        build: |p, v| {
            let amount = Expr::Const(p.n(0)?);
            let kind = single_kind(p, 0)?;
            effect(on_all(PokemonGroup::Field(YOU), kind, v, |target| {
                Effect::Heal { target, amount }
            })?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の{type}ポケモン{n}匹のHPを「{n}」回復する。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            heal_one(PokemonGroup::Field(YOU), p, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "残りHPが「{n}」以下の自分のポケモン{n}匹のHPを、すべて回復する。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let store = v.fresh()?;
            let weak = traits(PokemonTraits {
                damaged: true,
                remaining_hp: Some((Cmp::Le, Hp(p.n(0)?))),
                ..PokemonTraits::default()
            });
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), weak, 1, store),
                heal_all(Target::Chosen(store)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "エネルギーが{n}個以上ついている自分のバトルポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            let active = Target::Active(YOU);
            effect(Effect::when(
                at_least(Expr::Energies(active), p.n(0)?),
                Effect::Heal {
                    target: active,
                    amount: Expr::Const(p.n(1)?),
                },
            ))
        },
        follow: Follow::Nothing,
    },
    // 回復する効果では、ダメカンののっていないポケモンを選ばせない（上級ガイド p.27）。
    Phrase {
        key: "自分のポケモンを{n}匹まで選び、HPをそれぞれ「{n}」回復する。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: YOU,
                    from: PokemonGroup::Field(YOU),
                    filter: PokemonFilter::Damaged,
                    selection: up_to(p.n(0)?),
                    store,
                },
                Effect::Heal {
                    target: Target::Chosen(store),
                    amount: Expr::Const(p.n(1)?),
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の{kind}全員のHPを、すべて回復する。",
        build: |p, v| heal_kinds(PokemonGroup::Field(YOU), p.kind(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のバトル場の{kind}のHPを、すべて回復する。",
        build: |p, v| heal_kinds(PokemonGroup::Active(YOU), p.kind(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "つけたポケモンのHPをすべて回復する。",
        build: |_, v| effect(heal_all(v.chosen_pokemon()?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "回復したポケモンについているエネルギーを、すべてトラッシュする。",
        build: |_, v| {
            let healed = (v.healed).ok_or(BuildError::Unsupported("前の文で回復していない"))?;
            let each = v.fresh()?;
            let on_each = Target::Chosen(each);
            let discard = discard_all(CardSource::Attached(on_each), CardFilter::Any, v.fresh()?);
            // 覚えたのはダメカンがのっていたポケモンなので、残っていれば回復していない（公式 Q&A のモミと
            // ユキノオー）。
            let recovered = not(at_least_one(Expr::DamageCounters(on_each)));
            effect(Effect::ForEachPokemon {
                pokemon: healed,
                each,
                body: Box::new(Effect::when(recovered, discard)),
            })
        },
        follow: Follow::Nothing,
    },
    // --- エネルギー ---
    Phrase {
        key: "自分のベンチポケモン全員に、山札から{cards}を1枚ずつつける。",
        build: |p, v| {
            let (bench, any) = (PokemonGroup::Bench(YOU), PokemonFilter::Any);
            let attach = attach_one_to_each(own_deck(), energy_filter(p, 0)?, bench, any, v)?;
            effect(Effect::when(
                Cond::has_pokemon(bench, any),
                shuffled(attach),
            ))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分のベンチポケモン全員に、トラッシュから{cards}を1枚ずつつける。",
        build: |p, v| {
            let (bench, any) = (PokemonGroup::Bench(YOU), PokemonFilter::Any);
            effect(attach_one_to_each(
                own_discard(),
                energy_filter(p, 0)?,
                bench,
                any,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンを{n}匹まで選び、山札から{cards}を1枚ずつつける。",
        build: |p, v| {
            let (bench, any) = (PokemonGroup::Bench(YOU), PokemonFilter::Any);
            let (energy, most) = (energy_filter(p, 0)?, p.n(0)?);
            effect(shuffled_if_attached(attach_one_to_up_to(
                own_deck(),
                energy,
                bench,
                any,
                most,
                v,
            )?))
        },
        follow: Follow::Shuffle,
    },
    // 1 匹に 2 枚はつけられず、1 匹だけにつけてもよい（公式 Q&A のボルケニオン）。
    Phrase {
        key: "自分のベンチポケモンを{n}匹まで選び、トラッシュから{cards}を1枚ずつつける。",
        build: |p, v| {
            let (bench, any) = (PokemonGroup::Bench(YOU), PokemonFilter::Any);
            let (energy, most) = (energy_filter(p, 0)?, p.n(0)?);
            effect(attach_one_to_up_to(
                own_discard(),
                energy,
                bench,
                any,
                most,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチの{type}ポケモンを{n}匹まで選び、トラッシュから基本エネルギーを1枚ずつつける。",
        build: |p, v| {
            let (bench, most) = (PokemonGroup::Bench(YOU), p.n(0)?);
            let among = PokemonFilter::OfType(p.params.energy_type(0)?);
            let energy = CardFilter::BasicEnergy;
            effect(attach_one_to_up_to(
                own_discard(),
                energy,
                bench,
                among,
                most,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚選び、{to}につける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (group, among) = to(p, 1)?;
            let filter = energy_filter(p, 0)?;
            effect(shuffled_if_attached(attach_chosen_among(
                own_deck(),
                filter,
                exactly(1),
                group,
                among,
                v,
            )?))
        },
        follow: Follow::Shuffle,
    },
    // つけ替えたエネルギーは、このポケモンから離れるので、もう選べない。
    Phrase {
        key: "このポケモンについているエネルギーをすべて、ベンチポケモンに好きなようにつけ替える。",
        build: |_, v| {
            let (one, pokemon) = (v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(YOU);
            let from = CardSource::Attached(Target::This);
            let move_one = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from,
                    filter: CardFilter::Any,
                    selection: exactly(1),
                    store: one,
                },
                choose_pokemon(bench, PokemonFilter::Any, 1, pokemon),
                Effect::AttachEnergy {
                    cards: one,
                    to: Target::Chosen(pokemon),
                },
            ]);
            effect(Effect::when(
                Cond::has_pokemon(bench, PokemonFilter::Any),
                Effect::Repeat {
                    times: super::all_cards(from),
                    body: Box::new(move_one),
                },
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンについているエネルギーを{n}個選び、相手のベンチポケモンにつけ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let bench = PokemonGroup::Bench(OPPONENT);
            effect(move_opponents_energy(Target::Active(OPPONENT), bench, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについているエネルギーを{n}個選び、相手の別のポケモンにつけ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let field = PokemonGroup::Field(OPPONENT);
            effect(move_opponents_energy(Target::Field(OPPONENT), field, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のポケモン全員についている特殊エネルギーをそれぞれ{n}個ずつ選び、トラッシュする。",
        build: |p, v| {
            let selection = units(p.n(0)?);
            let field = PokemonGroup::Field(OPPONENT);
            effect(for_each(field, PokemonFilter::Any, v, |each, v| {
                let from = CardSource::Attached(each);
                move_chosen(from, special_energy(), selection, Destination::Discard, v)
            })?)
        },
        follow: Follow::Nothing,
    },
    // --- 「ポケモンのどうぐ」 ---
    Phrase {
        key: "相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」を、すべてトラッシュする。",
        build: |_, v| effect(strip(Target::Field(OPPONENT), v)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいの場のポケモンについている「ポケモンのどうぐ」を{n}枚まで選び、トラッシュする。",
        build: |p, v| {
            let from = CardSource::Tools(Target::BothFields);
            let selection = up_to(p.n(0)?);
            effect(move_chosen(
                from,
                CardFilter::Any,
                selection,
                Destination::Discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    // --- 入れ替え（上級ガイド p.25〜26） ---
    Phrase {
        key: "このポケモンをベンチの{kind}と入れ替える。",
        build: |p, v| {
            let with = v.fresh()?;
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Bench(YOU), single_kind(p, 0)?, 1, with),
                Effect::Switch {
                    player: YOU,
                    with,
                    receiver: SwitchReceiver::Active,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチの{type}ポケモン（「{card_name}」をのぞく）を{n}匹選び、バトルポケモンと入れ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let others = traits(PokemonTraits {
                energy_type: Some(p.params.energy_type(0)?),
                except_name: Some(p.params.card(0)?),
                ..PokemonTraits::default()
            });
            bring_up(others, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチの残りHPが「{n}」以下のポケモンを{n}匹選び、バトルポケモンと入れ替える。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let with = v.fresh()?;
            let weak = PokemonFilter::RemainingHpAtMost(Hp(p.n(0)?));
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Bench(OPPONENT), weak, 1, with),
                Effect::Switch {
                    player: OPPONENT,
                    with,
                    receiver: SwitchReceiver::Benched,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 場からもどす ---
    Phrase {
        key: "自分のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |p, v| {
            let store = v.fresh()?;
            let bench = PokemonGroup::Bench(YOU);
            effect(Effect::seq([
                choose_pokemon(bench, PokemonFilter::Any, p.n(0)?, store),
                move_pokemon(store, Destination::Hand),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 番 ---
    Phrase {
        key: "自分の番は終わる。",
        build: |_, _| effect(Effect::EndTurn),
        follow: Follow::Nothing,
    },
    // --- 次の番の効果 ---
    Phrase {
        key: "次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。",
        build: |p, _| change_attack_damage(p, BaseDamageChange::More(p.n(0)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。",
        build: |p, _| change_attack_damage(p, BaseDamageChange::Become(p.n(0)?)),
        follow: Follow::Nothing,
    },
    // ベンチにもどれば、また使える（公式 Q&A のウガツホムラex）。受けた効果は、ベンチにもどると消える。
    Phrase {
        key: "このワザを使ったなら、このポケモンは、バトル場をはなれるまで「{card_name}」が使えない。",
        build: |p, _| {
            let cannot = ContinuousEffect::CannotUseAttack(p.params.attack(0)?);
            lasting(Target::This, cannot, Duration::WhileInPlay)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーとにげるためのエネルギーが、それぞれ無色エネルギー{n}個ぶん多くなる。",
        build: |p, _| {
            let more = energies(p)?;
            let costs = [
                ContinuousEffect::AttackCost(more),
                ContinuousEffect::RetreatCost(more),
            ];
            effect(Effect::seq(costs.map(|cost| {
                continuous(Target::Active(OPPONENT), cost, Duration::OpponentsNextTurn)
            })))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを2回投げる。",
        build: |_, _| {
            let coin = continuous(
                Target::Active(OPPONENT),
                ContinuousEffect::AttackNeedsHeads,
                Duration::OpponentsNextTurn,
            );
            effect(Effect::seq([coin.clone(), coin]))
        },
        follow: Follow::RequiredNote("1回でもウラなら、そのワザは失敗。"),
    },
    Phrase {
        key: "次の相手の番、このポケモンが進化ポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p, _| {
            let less = ContinuousEffect::DamageTakenFromOpponents {
                amount: -p.params.signed(0)?,
                from: AttackerKind::Evolved,
            };
            lasting(Target::This, less, Duration::OpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。",
        build: |p, _| super::no_damage_from(attacker(p)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の自分の番の終わりまで、このワザを受けたポケモンの弱点は{type}タイプになる。",
        build: |p, _| {
            let weakness = ContinuousEffect::WeaknessType(p.params.energy_type(0)?);
            let until = Duration::UntilEndOfOwnNextTurn;
            lasting(Target::Active(OPPONENT), weakness, until)
        },
        follow: Follow::RequiredNote("弱点は「×2」でダメージ計算をする。"),
    },
    // プレイヤーが受けるので、あとからどくになったポケモンもにげられない。
    Phrase {
        key: "次の相手の番、相手のどくのポケモンは、にげられない。",
        build: |_, _| {
            let poisoned = FieldState::InCondition(SpecialCondition::Poisoned);
            let own = FieldFilter::new(Whose::Own, Position::Any).in_state(poisoned);
            effect(Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Field(own),
                effect: ContinuousEffect::Cannot(PokemonAction::Retreat),
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
        },
        follow: Follow::RequiredNote("（新しくどくにしたポケモンもふくむ。）"),
    },
    Phrase {
        key: "次の自分の番、自分のポケモン全員は、ワザが使えない。",
        build: |_, _| no_attacks(Duration::OwnNextTurn),
        follow: Follow::RequiredNote("（新しく場に出したポケモンもふくむ。）"),
    },
    Phrase {
        key: "ダメカンがのっている相手のポケモン全員に、それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let count = Expr::Const(p.n(0)?);
            let (group, hurt) = (PokemonGroup::Field(OPPONENT), PokemonFilter::Damaged);
            effect(on_all(group, hurt, v, |all| place(all, count))?)
        },
        follow: Follow::Nothing,
    },
];

/// 自分のタイプで絞ったポケモンを 1 匹選び、HP を回復する。
fn heal_one(group: PokemonGroup, p: &Bound, vars: &mut Vars) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    let filter = damaged(PokemonFilter::OfType(p.params.energy_type(0)?))?;
    effect(Effect::seq([
        choose_pokemon(group, filter, 1, store),
        Effect::Heal {
            target: Target::Chosen(store),
            amount: Expr::Const(p.n(1)?),
        },
    ]))
}

fn energies(p: &Bound) -> Result<i8, BuildError> {
    i8::try_from(p.n(0)?).map_err(|_| BuildError::Unsupported("エネルギーの数が多すぎる"))
}

/// 「」の名前のポケモンを指す句の型。
pub(crate) const NAMED: &[Phrase] = &[
    Phrase {
        key: "自分の場の「{card_name}」の数×{n}ダメージ。",
        build: |p, _| times(None, named_count(p, PokemonGroup::Field(YOU))?, p.n(0)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュにある「{card_name}」の枚数×{n}ダメージ。",
        build: |p, _| {
            let count = Expr::CardsMatching {
                from: own_discard(),
                filter: CardFilter::SameName(p.params.card(0)?),
            };
            times(None, count, p.n(0)?)
        },
        follow: Follow::Nothing,
    },
];

fn at_least(count: Expr, n: u16) -> Cond {
    Cond::Compare(count, Cmp::Ge, Expr::Const(n))
}

/// 自分のベンチに、`index` 番目の「」の名前のポケモンがいる。
fn on_bench(p: &Bound, index: usize) -> Result<Cond, BuildError> {
    let named = PokemonFilter::SameName(p.params.card(index)?);
    Ok(Cond::has_pokemon(PokemonGroup::Bench(YOU), named))
}

fn in_discard(filter: CardFilter) -> Expr {
    Expr::CardsMatching {
        from: own_discard(),
        filter,
    }
}

/// 条件の句の型。
pub(crate) const CONDITIONS: &[Condition] = &[
    Condition {
        key: "自分の場に{kind}がいる",
        build: |p| Ok(has_kind(PokemonGroup::Field(YOU), p.kind(0)?)),
    },
    Condition {
        key: "自分の場に{kind}が{n}匹以上いる",
        build: |p| {
            let count = count_kind(PokemonGroup::Field(YOU), p.kind(0)?);
            Ok(at_least(count, p.n(0)?))
        },
    },
    Condition {
        key: "自分のバトルポケモンが特性「おまつりおんど」を持つポケモン",
        build: |_| {
            let skill = ptcg_cards::skill_name_id("おまつりおんど")
                .map(ptcg_engine::Skill::Ability)
                .ok_or(BuildError::Unsupported("一覧に無い特性"))?;
            let active = PokemonGroup::Active(YOU);
            Ok(Cond::has_pokemon(active, PokemonFilter::WithSkill(skill)))
        },
    },
    Condition {
        key: "自分の場に{type}エネルギーが{n}個以上ある",
        build: |p| {
            let count = Expr::EnergiesOf(Target::Field(YOU), p.params.energy_type(0)?);
            Ok(at_least(count, p.n(0)?))
        },
    },
    Condition {
        key: "自分のトラッシュに{cards}が{n}枚以上ある",
        build: |p| Ok(at_least(in_discard(p.cards(0)?), p.n(0)?)),
    },
    Condition {
        key: "自分のトラッシュに{cards}が{n}枚以上ない",
        build: |p| Ok(not(at_least(in_discard(p.cards(0)?), p.n(0)?))),
    },
    Condition {
        key: "相手のベンチポケモンの数が{n}匹以上",
        build: |p| {
            let count = Expr::PokemonCount(Target::Bench(OPPONENT));
            Ok(at_least(count, p.n(0)?))
        },
    },
];

/// 「」の名前のカードを指す、条件の句の型。
pub(crate) const NAMED_CONDITIONS: &[Condition] = &[
    Condition {
        key: "自分の場に「{card_name}」がいる",
        build: |p| in_play(p, 0),
    },
    Condition {
        key: "自分の場に「{card_name}」「{card_name}」がいる",
        build: |p| Ok(Cond::And(vec![in_play(p, 0)?, in_play(p, 1)?])),
    },
    Condition {
        key: "自分のベンチに「{card_name}」がいる",
        build: |p| on_bench(p, 0),
    },
    Condition {
        key: "自分のベンチの「{card_name}」にダメカンがのっている",
        build: |p| {
            let hurt = traits(PokemonTraits {
                name: Some(p.params.card(0)?),
                damaged: true,
                ..PokemonTraits::default()
            });
            Ok(Cond::has_pokemon(PokemonGroup::Bench(YOU), hurt))
        },
    },
    Condition {
        key: "自分のトラッシュに「{card_name}」がある",
        build: |p| {
            let named = CardFilter::SameName(p.params.card(0)?);
            Ok(at_least_one(in_discard(named)))
        },
    },
];

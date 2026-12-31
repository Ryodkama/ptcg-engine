//! きぜつさせる、山札から進化させる、きぜつの記録、番と番の中でしたことの条件の句のテスト（#204）。

use ptcg_cards::parts::TrainerText;
use ptcg_engine::{
    AbilityLimit, CardTag, EvolveTiming, FieldFilter, FirstTurn, Hp, KnockOutCondition,
    LastAttacker, PassiveCondition, Position, PrizeSource, Trigger, TriggerPokemon, TriggerWhen,
    UseCost, UseEffect,
};

use super::phrases::zone;
use super::usage::{ability, trainer};
use super::*;

const PLUS: Option<Damage> = Some(Damage {
    base: 30,
    mark: Some(DamageMark::Plus),
});
const PLAIN: Option<Damage> = Some(Damage {
    base: 30,
    mark: None,
});
const TIMES: Option<Damage> = Some(Damage {
    base: 30,
    mark: Some(DamageMark::Times),
});

/// ワザの句の型と条件の句の型の例。
pub(super) const EXAMPLES: &[(&str, Option<Damage>)] = &[
    // --- きぜつ ---
    (
        "相手のバトルポケモンをきぜつさせる。その後、このポケモンに200ダメージ。",
        None,
    ),
    ("おたがいのバトルポケモンをきぜつさせる。", None),
    (
        "コインを1回投げオモテなら、相手のバトル場のたねポケモンをきぜつさせる。ウラなら、相手のベンチのたねポケモンを1匹選び、きぜつさせる。",
        None,
    ),
    (
        "コインを3回投げ、すべてオモテなら、相手のポケモンを1匹選び、きぜつさせる。",
        None,
    ),
    (
        "ダメカンが6個のっている相手のポケモンを1匹選び、きぜつさせる。",
        None,
    ),
    (
        "相手のバトルポケモンにのっているダメカンが6個なら、そのポケモンをきぜつさせる。",
        None,
    ),
    (
        "相手のバトルポケモンに特殊エネルギーがついているなら、そのポケモンをきぜつさせる。",
        None,
    ),
    (
        "おたがいの場のポケモン（このポケモンをのぞく）の中から、残りHPが一番少ないポケモンを1匹選び、きぜつさせる。",
        None,
    ),
    (
        "残りHPが「50」以下の相手のポケモン全員を、それぞれきぜつさせる。",
        None,
    ),
    (
        "次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。",
        PLAIN,
    ),
    (
        "このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを1枚多くとる。",
        PLAIN,
    ),
    (
        "次の自分の番、このワザを受けたポケモンがきぜつしたとき、サイドを2枚多くとる。",
        PLAIN,
    ),
    (
        "自分の手札から「基本草エネルギー」を6枚トラッシュし、相手のバトルポケモンをきぜつさせる。6枚トラッシュできないなら、このワザは失敗。",
        None,
    ),
    // --- 山札から進化 ---
    (
        "このワザは、先攻プレイヤーの最初の番でも使える。このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。",
        None,
    ),
    (
        "自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。",
        None,
    ),
    (
        "自分のベンチポケモン全員からそれぞれ進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。",
        None,
    ),
    (
        "自分の悪ポケモンを2匹まで選び、そのポケモンから進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。",
        None,
    ),
    // --- きぜつの記録 ---
    (
        "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、90ダメージ追加。",
        PLUS,
    ),
    (
        "前の相手の番に、ワザのダメージで、自分の闘ポケモンがきぜつしていたなら、120ダメージ追加。",
        PLUS,
    ),
    (
        "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、90ダメージ追加し、相手のバトルポケモンをマヒにする。",
        PLUS,
    ),
    // --- 番 ---
    (
        "このワザは、後攻プレイヤーの最初の番には使えない。自分のベンチポケモンの数×30ダメージ。",
        TIMES,
    ),
    (
        "このワザは、後攻プレイヤーの最初の番にだけ使える。次の相手の番、相手は手札からサポートを出して使えない。",
        None,
    ),
    (
        "このワザは、後攻プレイヤーの最初の番にだけ使える。相手のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。",
        None,
    ),
    (
        "後攻プレイヤーの最初の番なら、相手のバトルポケモンをマヒにする。",
        PLAIN,
    ),
    // --- 番の中でしたこと、前の番のワザ ---
    (
        "この番、手札からサポートを出して使っていたなら、90ダメージ追加。",
        PLUS,
    ),
    (
        "この番に、手札から、名前に「ロケット団」とつくサポートを出して使っていたなら、100ダメージ追加。",
        PLUS,
    ),
    (
        "この番、手札から「カラミンゴ」を出して使っていたなら、60ダメージ追加。",
        PLUS,
    ),
    (
        "この番に、手札から「カラミンゴ」を出して使っていたなら、60ダメージ追加。",
        PLUS,
    ),
    (
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンに120ダメージ。この番、手札から「カラミンゴ」を出して使っていないなら、このワザは失敗。",
        None,
    ),
    (
        "相手の山札を上から1枚トラッシュする。この番、手札から「古代」のサポートを出して使っていたなら、さらに3枚トラッシュする。",
        None,
    ),
    (
        "相手は相手自身の手札を1枚選び、トラッシュする。この番、このポケモンが「カラミンゴ」から進化していたなら、さらに2枚トラッシュする。",
        None,
    ),
    (
        "この番に、このポケモンが「カラミンゴ」から進化していたなら、80ダメージ追加。",
        PLUS,
    ),
    (
        "相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。この番、このポケモンが「カラミンゴ」から進化していないなら、このワザは失敗。",
        None,
    ),
    (
        "この番、このポケモンに進化していたなら、このワザは失敗。",
        PLAIN,
    ),
    (
        "この番、手札からこのポケモンに「ポケモンのどうぐ」をつけていたなら、70ダメージ追加。",
        PLUS,
    ),
    (
        "この番、このポケモンのHPを回復していたなら、90ダメージ追加。",
        PLUS,
    ),
    (
        "このワザは、前の自分の番に、このポケモンが「しびればり」を使っていなければ使えない。",
        PLAIN,
    ),
    (
        "相手のベンチポケモンを2匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。前の自分の番に、自分のポケモンが「エンジェライト」を使っていたなら、このワザは使えない。",
        None,
    ),
    (
        "前の自分の番に、このポケモンが「ころがる」を使っていたなら、80ダメージ追加。",
        PLUS,
    ),
    (
        "前の自分の番、このポケモンが「ころがる」を使っていたなら、90ダメージ追加。",
        PLUS,
    ),
    (
        "前の自分の番、このポケモン以外の「古代」のポケモンがワザを使っていたなら、150ダメージ追加。",
        PLUS,
    ),
];

fn knock_out(target: Target) -> Effect {
    Effect::KnockOut { target }
}

const BY_DAMAGE: KnockOutCondition =
    KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);

fn knocked_out(pokemon: PokemonFilter) -> Cond {
    Cond::KnockedOutLastTurnWhere {
        player: YOU,
        pokemon,
        when: BY_DAMAGE,
    }
}

fn holds(cond: Cond, amount: u16) -> Vec<DamageSpec> {
    let bonus = Expr::Mul(b(Expr::Holds(Box::new(cond))), b(c(amount)));
    vec![opp_active(Expr::Add(b(c(30)), b(bonus)))]
}

/// 「その後」は、きぜつさせられたときだけ（公式 Q&A のトドロクツキex「くるいえぐる」とリククラゲex）。
#[test]
fn damage_after_a_knock_out_needs_the_knock_out() {
    assert_eq!(
        def(EXAMPLES[0].0, None),
        only_effects(
            knock_out(Target::Active(OPP))
                .and_then(Effect::Damage(DamageSpec::new(Target::This, c(200))))
        )
    );
}

/// 「そのポケモン」は、相手のバトルポケモンの条件のあとでだけ読める。ダメカンの条件は、ダメージの表記の
/// 無いワザだけ。
#[test]
fn that_pokemon_is_the_opponents_active_pokemon() {
    let six = Cond::Compare(Expr::DamageCounters(Target::Active(OPP)), Cmp::Eq, c(6));
    let text = "相手のバトルポケモンにのっているダメカンが6個なら、そのポケモンをきぜつさせる。";
    assert_eq!(
        def(text, None),
        only_effects(Effect::when(six, knock_out(Target::Active(OPP))))
    );
    assert_eq!(
        rejected_with(text, PLAIN),
        Rejection::Damage(AttackTextError::Printed)
    );
    for text in [
        "そのポケモンをきぜつさせる。",
        "このポケモンが特殊状態なら、そのポケモンをきぜつさせる。",
        "コインを1回投げオモテなら、そのポケモンをきぜつさせる。",
    ] {
        assert!(is_rule(&rejected(text)), "{text}");
    }
}

/// 選ぶポケモンの条件。
#[test]
fn pokemon_to_knock_out_are_selected() {
    let chosen = |from, filter| {
        only_effects(Effect::seq([
            choose(from, filter, 1, Var(0)),
            knock_out(Target::Chosen(Var(0))),
        ]))
    };
    for (text, from, filter) in [
        (
            "ダメカンが6個のっている相手のポケモンを1匹選び、きぜつさせる。",
            PokemonGroup::Field(OPP),
            PokemonFilter::WithDamageCounters(6),
        ),
        (
            "おたがいの場のポケモン（このポケモンをのぞく）の中から、残りHPが一番少ないポケモンを1匹選び、きぜつさせる。",
            PokemonGroup::BothFields,
            PokemonFilter::LeastRemainingHpExceptThis,
        ),
        (
            "相手のベンチのたねポケモンを1匹選び、きぜつさせる。",
            PokemonGroup::Bench(OPP),
            PokemonFilter::OfStage(Stage::Basic),
        ),
    ] {
        assert_eq!(def(text, None), chosen(from, filter), "{text}");
    }
    assert_eq!(
        def(
            "残りHPが「50」以下の相手のポケモン全員を、それぞれきぜつさせる。",
            None
        ),
        only_effects(Effect::seq([
            Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(OPP),
                filter: PokemonFilter::RemainingHpAtMost(Hp(50)),
                store: Var(0),
            },
            knock_out(Target::Chosen(Var(0))),
        ]))
    );
}

/// サイドを多くとるのは、プレイヤーが受ける効果。2 匹以上にダメージを与えるワザでは、何枚多くとるかが
/// 決まらない。
#[test]
fn more_prizes_need_a_knock_out_by_this_attack() {
    let more = Effect::ApplyContinuousToPlayer {
        player: YOU,
        recipients: Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
        effect: ContinuousEffect::PrizesTaken {
            amount: 1,
            when: BY_DAMAGE,
        },
        duration: Duration::ThisTurn,
        per: None,
    };
    let text = "このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを1枚多くとる。";
    assert_eq!(
        def(text, PLAIN).effects,
        Some(Effect::when(Cond::KnockedOutByThisAttack(OPP), more))
    );
    let two = format!("相手のベンチポケモン1匹にも、30ダメージ。{text}");
    assert!(is_rule(&rejected_with(&two, PLAIN)));
    assert!(is_rule(&rejected("サイドを1枚多くとる。")));
    assert!(is_rule(&rejected(
        "コインを1回投げオモテなら、サイドを1枚多くとる。"
    )));
}

fn evolutions(of: Target, store: Var) -> Effect {
    Effect::ChooseCards {
        chooser: YOU,
        from: zone(YOU, CardZone::Deck),
        filter: CardFilter::EvolvesFrom(of, EvolveTiming::AnyTime),
        selection: Selection::Exactly(c(1)),
        store,
    }
}

fn shuffled(effects: impl IntoIterator<Item = Effect>) -> Effect {
    Effect::seq([Effect::seq(effects), Effect::ShuffleDeck { player: YOU }])
}

#[test]
fn evolving_from_the_deck() {
    let [this, each, card] = [Var(0), Var(1), Var(2)];
    let evolve = |card, pokemon| Effect::Evolve { card, pokemon };
    let one = "このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。";
    assert_eq!(
        def(one, None),
        only_effects(shuffled([
            evolutions(Target::This, Var(0)),
            Effect::CollectPokemon {
                target: Target::This,
                store: Var(1),
            },
            evolve(Var(0), Var(1)),
        ]))
    );
    let each_one = Effect::ForEachPokemon {
        pokemon: this,
        each,
        body: Box::new(Effect::seq([
            evolutions(Target::Chosen(each), card),
            evolve(card, each),
        ])),
    };
    let everyone = "自分のベンチポケモン全員からそれぞれ進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。";
    assert_eq!(
        def(everyone, None),
        only_effects(shuffled([
            Effect::CollectPokemon {
                target: Target::Bench(YOU),
                store: this,
            },
            each_one,
        ]))
    );
    // 山札を切る文が無ければ読まない。
    assert!(is_rule(&rejected(
        one.trim_end_matches("そして山札を切る。")
    )));
}

/// 「前の相手の番に、ワザのダメージで」は、ポケモンの条件と一緒に 1 つのきぜつについて判定する。
#[test]
fn knock_outs_of_the_last_turn_add_damage() {
    let text = |who| {
        format!(
            "前の相手の番に、ワザのダメージで、自分の{who}がきぜつしていたなら、120ダメージ追加。"
        )
    };
    let hop = ptcg_cards::owner_id("ホップ")
        .map(CardTag::OwnedBy)
        .unwrap();
    for (who, filter) in [
        ("ポケモン", PokemonFilter::Any),
        ("闘ポケモン", PokemonFilter::OfType(EnergyType::Fighting)),
        ("「ホップのポケモン」", PokemonFilter::WithTag(hop)),
    ] {
        let expected = holds(knocked_out(filter), 120);
        assert_eq!(def(&text(who), PLUS).damage, expected, "{who}");
    }
    // 1 つの条件が、ダメージの追加と効果の両方にかかる。
    let both = def(
        "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、90ダメージ追加し、相手のバトルポケモンをマヒにする。",
        PLUS,
    );
    let cond = || knocked_out(PokemonFilter::Any);
    let inflict = Effect::apply_condition(Target::Active(OPP), SpecialCondition::Paralyzed);
    assert_eq!(both.damage, holds(cond(), 90));
    assert_eq!(both.effects, Some(Effect::when(cond(), inflict)));
}

/// 使える番と条件は、効果ではなく、ワザの定義が持つ。
#[test]
fn attacks_have_conditions_to_be_used() {
    let used = |user, name: &str| Cond::AttackedLastTurn {
        player: YOU,
        user,
        attack: Some(name.to_owned()),
    };
    let not = |cond| Cond::Not(Box::new(cond));
    let draw = "自分の山札を1枚引く。";
    for (before, after, condition) in [
        (
            "このワザは、後攻プレイヤーの最初の番には使えない。",
            "",
            not(Cond::SecondPlayersFirstTurn),
        ),
        (
            "このワザは、後攻プレイヤーの最初の番にだけ使える。",
            "",
            Cond::SecondPlayersFirstTurn,
        ),
        (
            "このワザは、前の自分の番に、このポケモンが「ころがる」を使っていなければ使えない。",
            "",
            used(LastAttacker::This, "ころがる"),
        ),
        // 効果のあとに書かれていても、ワザを選ぶ前に決まる。
        (
            "",
            "前の自分の番に、自分のポケモンが「ころがる」を使っていたなら、このワザは使えない。",
            not(used(LastAttacker::Any, "ころがる")),
        ),
    ] {
        let def = def(&format!("{before}{draw}{after}"), None);
        assert_eq!(def.condition, Some(condition), "{before}{after}");
        assert_eq!(def.first_turn, FirstTurn::Forbidden);
        assert!(def.effects.is_some());
    }
    let first = def(
        &format!("このワザは、先攻プレイヤーの最初の番でも使える。{draw}"),
        None,
    );
    assert_eq!(
        (first.condition, first.first_turn),
        (None, FirstTurn::Allowed)
    );
    assert!(is_rule(&rejected("このワザは使えない。")));
}

/// 「このワザは失敗」が効果のあとに書かれていても、使う前に決まる条件なら、ダメージの前に判定する
/// （上級ガイド p.39）。ワザの途中で変わる条件は読まない。
#[test]
fn a_failure_settled_before_the_attack_can_be_written_last() {
    let def = def(
        "自分の山札を1枚引く。この番、このポケモンが「カラミンゴ」から進化していないなら、このワザは失敗。",
        None,
    );
    let evolved = Cond::EvolvedFrom(Target::This, FLAMIGO);
    assert_eq!(
        def.before_damage,
        Some(Effect::when(
            Cond::Not(Box::new(evolved)),
            Effect::FailAttack
        ))
    );
    assert!(is_rule(&rejected(
        "自分の山札を1枚引く。自分の手札が3枚でないなら、このワザは失敗。"
    )));
}

/// 「さらに{n}枚トラッシュする。」は、すぐ前の文と同じところからトラッシュする。
#[test]
fn discarding_more_continues_the_previous_sentence() {
    let more = "この番、手札からサポートを出して使っていたなら、さらに3枚トラッシュする。";
    let cond = || Cond::PlayedThisTurn(YOU, CardFilter::Trainer(TrainerKind::Supporter));
    let deck = def(
        &format!("相手の山札を上から1枚トラッシュする。{more}"),
        None,
    );
    let mill = |n, store| Effect::DiscardDeckTop {
        player: OPP,
        count: c(n),
        store,
    };
    assert_eq!(
        deck,
        only_effects(Effect::seq([
            mill(1, Var(0)),
            Effect::when(cond(), mill(3, Var(1)))
        ]))
    );
    let hand = def(
        &format!("相手は相手自身の手札を1枚選び、トラッシュする。{more}"),
        None,
    );
    let Some(Effect::Seq(effects)) = hand.effects else {
        panic!("2 つの効果ではない");
    };
    let Some(Effect::If { then, .. }) = effects.last() else {
        panic!("条件が無い");
    };
    let Effect::Seq(steps) = then.as_ref() else {
        panic!("選んでトラッシュしない");
    };
    assert!(matches!(steps[0], Effect::ChooseCards { chooser: OPP, .. }));
    for text in [more.to_owned(), format!("自分の山札を1枚引く。{more}")] {
        assert!(is_rule(&rejected(&text)), "{text}");
    }
}

/// 出して使うのはトレーナーズだけ。
#[test]
fn only_trainers_are_played() {
    assert!(is_unsupported(&rejected_with(
        "この番、手札からたねポケモンを出して使っていたなら、90ダメージ追加。",
        PLUS
    )));
}

/// 自身をきぜつさせることはコストで、何も変わらない効果のためには使えない。
#[test]
fn an_ability_that_knocks_itself_out_has_a_cost() {
    let ability = ability(
        "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。相手のポケモン1匹に、ダメカンを5個のせる。",
    );
    let activated = ability.activated.unwrap();
    assert_eq!(activated.limit, AbilityLimit::OncePerTurn);
    assert_eq!(activated.usage.cost, Some(UseCost::KnockOutThis));
}

/// 手札で使う特性は、起動の特性にしない。自身をトラッシュすることはコスト。
#[test]
fn an_ability_used_in_the_hand_is_not_an_ability_on_the_field() {
    let frame =
        "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、このカードをトラッシュする。";
    let ability = ability(&format!("{frame}自分の山札を1枚引く。"));
    assert_eq!(ability.activated, None);
    let usage = ability.activated_in_hand.unwrap().usage;
    assert_eq!(usage.cost, Some(UseCost::DiscardThis));
}

/// 見るだけの文のあとの「その後、」は、見るカードがあるときに行う（公式 Q&A のカラマネロ「サイコビジョン」）。
/// 「自分のスタジアム」は、相手のスタジアムでは満たさない。
#[test]
fn looking_and_own_stadiums_become_conditions() {
    let looked = ability(
        "自分の番に1回使える。相手の山札を上から1枚見て、もとにもどす。その後、自分の山札を1枚引く。",
    );
    let Effect::Seq(effects) = looked.activated.unwrap().usage.effect else {
        panic!("順に行わない");
    };
    assert!(matches!(
        effects[..],
        [
            Effect::LookAtDeckTop {
                player: PlayerSpec::Opponent,
                ..
            },
            Effect::If { .. },
        ]
    ));
    let own =
        ability("場に自分のスタジアムが出ているなら、自分の番に1回使える。自分の山札を1枚引く。");
    let condition = Cond::Compare(
        Expr::CardsMatching {
            from: CardSource::StadiumOf(PlayerSpec::You),
            filter: CardFilter::Any,
        },
        Cmp::Ge,
        c(1),
    );
    assert_eq!(own.activated.unwrap().usage.condition, condition);
}

#[test]
fn passives_about_knock_outs_and_first_turns() {
    let passives = |text| ability(text).passives;
    for (text, effect, condition) in [
        (
            "このポケモンは、先攻プレイヤーの最初の番でも、ワザが使える。",
            ContinuousEffect::AttackOnFirstTurn,
            PassiveCondition::Always,
        ),
        (
            "このポケモンは、後攻プレイヤーの最初の番なら、出したばかりでも進化できる。",
            ContinuousEffect::EvolveAnyTurn,
            PassiveCondition::SecondPlayersFirstTurn,
        ),
        (
            "このポケモンが使うワザのダメージで、相手のたねポケモンがきぜつしたなら、サイドを1枚多くとる。",
            ContinuousEffect::MorePrizes {
                count: 1,
                from: PrizeSource::OfStage(Stage::Basic),
            },
            PassiveCondition::Always,
        ),
    ] {
        let expected = ptcg_engine::Passive::new(Recipients::This, effect).only_while(condition);
        assert_eq!(passives(text), [expected], "{text}");
    }
    let damp = "このポケモンがいるかぎり、おたがいのポケモン全員は、そのポケモン自身をきぜつさせる効果の特性が、すべてなくなる。";
    let everyone = FieldFilter::new(Whose::Both, Position::Any);
    assert_eq!(
        passives(damp),
        [ptcg_engine::Passive::new(
            Recipients::Field(everyone),
            ContinuousEffect::NegateSelfKnockOutAbilities
        )]
    );
}

/// 「バトル場で」のあるなしで、働く出来事が違う。コインは、続く「オモテなら、」が使う。
#[test]
fn a_knocked_out_pokemon_flips_a_coin() {
    for (place, when) in [
        ("バトル場で", {
            KnockOutCondition::AttackDamageInActive(DamageCondition::OpponentsPokemon)
        }),
        ("", BY_DAMAGE),
    ] {
        let text = format!(
            "このポケモンが、{place}相手のポケモンからワザのダメージを受けてきぜつしたとき、自分はコインを1回投げる。オモテなら、ワザを使ったポケモンをきぜつさせる。"
        );
        let expected = Trigger {
            when: TriggerWhen::KnockedOut {
                pokemon: TriggerPokemon::This,
                when,
            },
            effect: Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: Flips::Times(c(1)),
                    store: Var(0),
                },
                Effect::when(Cond::heads(Var(0)), knock_out(Target::AttackUser)),
            ]),
        };
        assert_eq!(ability(&text).triggers, [expected], "{text}");
    }
}

fn used(kind: TrainerKind, text: &str) -> UseEffect {
    match trainer(kind, text) {
        TrainerText::Use(usage)
        | TrainerText::StadiumUse(usage)
        | TrainerText::StadiumUseWithPassives(usage, _)
        | TrainerText::UseWithPassives(usage, _)
        | TrainerText::UseAndFromDiscard { played: usage, .. } => *usage,
        TrainerText::Passives(_)
        | TrainerText::WhenDrawn(_)
        | TrainerText::WhenTakenAsPrize(_)
        | TrainerText::TakesFirstTurn
        | TrainerText::Triggers(_)
        | TrainerText::PassivesAndTriggers(..)
        | TrainerText::ReplacingStadium { .. }
        | TrainerText::SidedStadium(_)
        | TrainerText::Fossil(_)
        | TrainerText::Machine { .. } => panic!("使わない：{text}"),
    }
}

/// 使える条件の文。
#[test]
fn trainers_are_used_under_conditions() {
    let draw = "自分の山札を1枚引く。";
    let rocket = ptcg_cards::owner_id("ロケット団")
        .map(CardTag::OwnedBy)
        .unwrap();
    let knocked_out = |tag| Cond::KnockedOutLastTurnWhere {
        player: YOU,
        pokemon: PokemonFilter::WithTag(tag),
        when: KnockOutCondition::Any,
    };
    let in_play = NAMED_CARDS.map(|(_, card)| {
        Cond::has_pokemon(PokemonGroup::Field(YOU), PokemonFilter::SameName(card))
    });
    for (text, condition) in [
        (
            "このカードは、前の相手の番に、自分の「ロケット団のポケモン」がきぜつしていなければ使えない。",
            knocked_out(rocket),
        ),
        (
            "このカードは、前の相手の番に、自分の「メガシンカex」がきぜつしていなければ使えない。",
            knocked_out(CardTag::MegaEx),
        ),
        (
            "このカードは、後攻プレイヤーの最初の番しか使えない。",
            Cond::SecondPlayersFirstTurn,
        ),
        (
            "このカードは、自分の場に「カラミンゴ」「ルナトーン」「ソルロック」「ポッポ」「ヤドン」「イーブイ」がいなければ使えない。",
            Cond::And(in_play.to_vec()),
        ),
    ] {
        let usage = used(TrainerKind::Supporter, &format!("{text}{draw}"));
        assert_eq!(usage.condition, condition, "{text}");
    }
    let usage = used(
        TrainerKind::Stadium,
        "この番、手札からサポートを出して使っていたプレイヤーは、自分の番ごとに1回、自分の山札を2枚引いてよい。",
    );
    let supporter = CardFilter::Trainer(TrainerKind::Supporter);
    assert_eq!(usage.condition, Cond::PlayedThisTurn(YOU, supporter));
}

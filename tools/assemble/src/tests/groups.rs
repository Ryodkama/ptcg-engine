//! ポケモンのまとまり（持ち主、「古代」「未来」、ポケモンV）と、名前に含まれる言葉の言い回しのテスト
//! （#173、#168）。

use ptcg_cards::parts::TrainerText;
use ptcg_cards::{name_part_id, owner_id};
use ptcg_engine::{
    AttackerKind, CardTag, FieldFilter, KnockOutCondition, NamePartId, Passive, PassiveCondition,
    Position, TagFilter,
};

use super::phrases::{attach_then_shuffle, cards, move_to, up_to, zone};
use super::usage::{ability, trainer};
use super::*;

const PLUS: Option<Damage> = Some(Damage {
    base: 30,
    mark: Some(DamageMark::Plus),
});

fn owned(owner: &str) -> CardTag {
    CardTag::OwnedBy(owner_id(owner).unwrap())
}

fn part(part: &str) -> NamePartId {
    name_part_id(part).unwrap()
}

fn tagged(tag: CardTag) -> FieldFilter {
    FieldFilter::new(Whose::Own, Position::Any).tagged(TagFilter::With(tag))
}

fn passives(text: &str) -> Vec<Passive> {
    ability(text).passives
}

fn tool_passives(text: &str) -> Vec<Passive> {
    let TrainerText::Passives(passives) = trainer(TrainerKind::Tool, text) else {
        panic!("継続効果ではない：{text}");
    };
    passives
}

/// 山札から選ぶカードの条件。
fn searched(cards: &str) -> CardFilter {
    let text =
        format!("自分の山札から{cards}を1枚選び、相手に見せて、手札に加える。そして山札を切る。");
    let Some(Effect::Seq(effects)) = def(&text, None).effects else {
        panic!("{text}");
    };
    let Some(Effect::ChooseCards { filter, .. }) = effects.into_iter().next() else {
        panic!("{text}");
    };
    filter
}

/// 効果文の言い回しごとの、カードの条件。「古代」のカードはトレーナーズも含み、ポケモンは含まない言葉と
/// 分ける。
#[test]
fn groups_select_cards() {
    let rocket = CardFilter::PokemonWithTag(owned("ロケット団"));
    let supporter = CardFilter::Trainer(TrainerKind::Supporter);
    for (text, filter) in [
        ("「ロケット団のポケモン」", rocket.clone()),
        (
            "たねポケモンの「ロケット団のポケモン」",
            CardFilter::BasicPokemon.and(rocket),
        ),
        (
            "「未来」のポケモン",
            CardFilter::PokemonWithTag(CardTag::Future),
        ),
        ("「古代」のカード", CardFilter::WithTag(CardTag::Ancient)),
        (
            "、名前に「ロケット団」とつくサポート",
            supporter.and(CardFilter::NameContains(part("ロケット団"))),
        ),
        (
            "、名前に「ロトム」とつくポケモン",
            CardFilter::Pokemon.and(CardFilter::NameContains(part("ロトム"))),
        ),
    ] {
        assert_eq!(searched(text), filter, "{text}");
    }
    // 知らない持ち主と言葉は読まない
    for text in ["「ギンガ団のポケモン」", "、名前に「ピカ」とつくポケモン"]
    {
        let text = format!(
            "自分の山札から{text}を1枚選び、相手に見せて、手札に加える。そして山札を切る。"
        );
        // 「」だけの指定は、その名前のカードが無いので組み立てない
        let rejected = rejected(&text);
        let unknown = matches!(rejected, Rejection::NoPhrase(_)) || is_unsupported(&rejected);
        assert!(unknown, "{text}: {rejected}");
    }
}

/// 「たね」と書かれていなければ、進化ポケモンも選べる（公式 Q&A のロトム「ロトコール」とロトムVSTAR）。
#[test]
fn pokemon_put_onto_the_bench_are_basic_only_when_written() {
    let rotom = || CardFilter::NameContains(part("ロトム"));
    let rocket = || CardFilter::PokemonWithTag(owned("ロケット団"));
    for (cards, filter) in [
        (
            "、名前に「ロトム」とつくポケモン",
            CardFilter::Pokemon.and(rotom()),
        ),
        ("「ロケット団のポケモン」", rocket()),
        (
            "たねポケモンの「ロケット団のポケモン」",
            CardFilter::BasicPokemon.and(rocket()),
        ),
    ] {
        let text =
            format!("自分の山札から{cards}を好きなだけ選び、ベンチに出す。そして山札を切る。");
        let search = Effect::search_deck(filter, Selection::AnyNumber, Destination::Bench, Var(0));
        assert_eq!(def(&text, None), only_effects(search), "{text}");
    }
}

#[test]
fn groups_are_counted_and_checked_in_play() {
    let matching = |from, filter| Expr::PokemonMatching { from, filter };
    let with = PokemonFilter::WithTag;
    for (text, count) in [
        (
            "相手の場の「ポケモンex・V」の数",
            matching(PokemonGroup::Field(OPP), with(CardTag::ExOrV)),
        ),
        (
            "自分の場の「古代」のポケモンの数",
            matching(PokemonGroup::Field(YOU), with(CardTag::Ancient)),
        ),
        (
            "自分のトラッシュにある、名前に「ロケット団」とつくサポートの枚数",
            Expr::CardsMatching {
                from: zone(YOU, CardZone::Discard),
                filter: CardFilter::Trainer(TrainerKind::Supporter)
                    .and(CardFilter::NameContains(part("ロケット団"))),
            },
        ),
    ] {
        assert_eq!(
            def(&format!("{text}×20ダメージ。"), times(20)).damage,
            [opp_active(Expr::Mul(b(c(20)), b(count)))],
            "{text}"
        );
    }
    let both = |player| {
        let on = |word| {
            b(matching(
                PokemonGroup::Field(player),
                PokemonFilter::NameContains(part(word)),
            ))
        };
        b(Expr::Add(on("ドガース"), on("マタドガス")))
    };
    let text =
        "おたがいの場の、名前に「ドガース」または「マタドガス」とつくポケモンの数×40ダメージ。";
    assert_eq!(
        def(text, times(40)).damage,
        [opp_active(Expr::Mul(
            b(c(40)),
            b(Expr::Add(both(YOU), both(OPP)))
        ))]
    );
}

/// 条件の式の値は `indicator` のテストで確かめるので、ここでは何を比べるかを見る。
#[test]
fn groups_are_conditions() {
    let has = |from, filter| Cond::has_pokemon(from, filter);
    let legend = Expr::CardsMatching {
        from: CardSource::Stadium,
        filter: CardFilter::NameContains(part("伝説")),
    };
    for (text, cond) in [
        (
            "相手のバトルポケモンが「ポケモンex・V」",
            has(
                PokemonGroup::Active(OPP),
                PokemonFilter::WithTag(CardTag::ExOrV),
            ),
        ),
        (
            "相手の場に「未来」のポケモンがいる",
            has(
                PokemonGroup::Field(OPP),
                PokemonFilter::WithTag(CardTag::Future),
            ),
        ),
        (
            "自分のベンチに、名前に「ニドキング」とつくポケモンがいる",
            has(
                PokemonGroup::Bench(YOU),
                PokemonFilter::NameContains(part("ニドキング")),
            ),
        ),
        (
            "名前に「伝説」とつくスタジアムが場に出ている",
            Cond::Compare(legend, Cmp::Ge, c(1)),
        ),
    ] {
        let bonus = Expr::Mul(b(indicator(&cond)), b(c(50)));
        assert_eq!(
            def(&format!("{text}なら、50ダメージ追加。"), PLUS).damage,
            [opp_active(Expr::Add(b(c(30)), b(bonus)))],
            "{text}"
        );
    }
}

/// 名前のカードを数える型は、種類の言葉の型と重ならない。
#[test]
fn named_cards_in_the_discard_are_counted() {
    let count = |filter| Expr::CardsMatching {
        from: zone(YOU, CardZone::Discard),
        filter,
    };
    for (name, filter) in [
        ("カラミンゴ", CardFilter::SameName(FLAMIGO)),
        (
            "基本水エネルギー",
            CardFilter::BasicEnergyOf(EnergyType::Water),
        ),
        (
            "ヒビキのポケモン",
            CardFilter::PokemonWithTag(owned("ヒビキ")),
        ),
    ] {
        let text = format!("自分のトラッシュにある「{name}」の枚数×60ダメージ追加。");
        let bonus = Expr::Mul(b(count(filter)), b(c(60)));
        assert_eq!(
            def(&text, PLUS).damage,
            [opp_active(Expr::Add(b(c(30)), b(bonus)))]
        );
    }
}

#[test]
fn groups_receive_passives() {
    let more = ContinuousEffect::DamageToOpponentsActive;
    let on = |filter, effect| Passive::new(Recipients::Field(filter), effect);
    let both = |filter: FieldFilter| FieldFilter {
        whose: Whose::Both,
        ..filter
    };
    for (text, expected) in [
        (
            "このポケモンがいるかぎり、自分の「シロナのポケモン」が使うワザの、相手のバトルポケモンへのダメージは「+30」される。",
            on(tagged(owned("シロナ")), more(30)),
        ),
        (
            "このポケモンがいるかぎり、自分の「未来」のポケモン（「カラミンゴ」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+20」される。",
            on(tagged(CardTag::Future).except_named(FLAMIGO), more(20)),
        ),
        (
            "このポケモンがいるかぎり、おたがいの場のたねポケモンの「ポケモンV」の特性は、すべてなくなる。",
            on(
                both(tagged(CardTag::V)).of_stage(Stage::Basic),
                ContinuousEffect::NegateAbilities,
            ),
        ),
        (
            "このポケモンがいるかぎり、おたがいの場の「ルールを持つポケモン」（「未来」のポケモンをのぞく）の特性は、すべてなくなる。",
            on(
                both(tagged(CardTag::RuleBox)).tagged(TagFilter::WithExcept {
                    with: CardTag::RuleBox,
                    except: CardTag::Future,
                }),
                ContinuousEffect::NegateAbilities,
            ),
        ),
        (
            "このポケモンは、相手の「ポケモンex・V」からワザのダメージを受けない。",
            Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                    CardTag::ExOrV,
                )),
            ),
        ),
    ] {
        assert_eq!(passives(text), [expected], "{text}");
    }
    // 名前で除くこともできる
    let text = "このポケモンがいるかぎり、自分の水ポケモン（「カラミンゴ」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+20」される。";
    let [
        Passive {
            recipients: Recipients::Field(filter),
            ..
        },
    ] = &passives(text)[..]
    else {
        panic!("{text}");
    };
    assert_eq!(filter.pokemon_type, Some(EnergyType::Water));
    assert!(filter.except_name.is_some());
}

#[test]
fn attacks_can_need_pokemon_in_play() {
    let cannot = Passive::new(
        Recipients::This,
        ContinuousEffect::Cannot(PokemonAction::Attack),
    );
    let opponents = FieldFilter {
        whose: Whose::Opponent,
        ..tagged(CardTag::ExOrV)
    };
    for (text, filter, count) in [
        (
            "自分の場の「ロケット団のポケモン」が4匹以上のときにしか、このポケモンはワザが使えない。",
            tagged(owned("ロケット団")),
            4,
        ),
        (
            "相手の場に「ポケモンex・V」がいないなら、このポケモンはワザが使えない。",
            opponents,
            1,
        ),
    ] {
        let few = PassiveCondition::FewerThan { filter, count };
        assert_eq!(passives(text), [cannot.clone().only_while(few)], "{text}");
    }
}

#[test]
fn a_named_tool_changes_the_types() {
    let add = |t| {
        Passive::new(Recipients::This, ContinuousEffect::AddType(t))
            .only_while(PassiveCondition::ToolAttached(FLAMIGO))
    };
    assert_eq!(
        passives(
            "このポケモンに「カラミンゴ」がついているかぎり、このポケモンは闘と鋼の2つのタイプになる。"
        ),
        [add(EnergyType::Fighting), add(EnergyType::Metal)]
    );
}

#[test]
fn tools_work_on_the_group_of_their_holder() {
    let on = |tag, effect| {
        Passive::new(Recipients::This, effect).only_while(PassiveCondition::Holder(tagged(tag)))
    };
    let more = ContinuousEffect::DamageToOpponentsActive;
    let hop = owned("ホップ");
    let lillie = owned("リーリエ");
    let less_prize = ContinuousEffect::PrizesTaken {
        amount: -1,
        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
    };
    let against_v = ContinuousEffect::DamageToOpponentsActiveWithTag {
        amount: 30,
        tag: CardTag::V,
    };
    for (text, expected) in [
        (
            "このカードをつけている「ホップのポケモン」は、ワザを使うためのエネルギーが無色エネルギー1個ぶん少なくなり、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。",
            vec![on(hop, ContinuousEffect::AttackCost(-1)), on(hop, more(30))],
        ),
        (
            "このカードをつけている「未来」のポケモンは、にげるためのエネルギーがすべてなくなり、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。",
            vec![
                on(CardTag::Future, ContinuousEffect::NoRetreatCost),
                on(CardTag::Future, more(20)),
            ],
        ),
        (
            "このカードをつけている「リーリエのポケモン」が、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。",
            vec![on(lillie, less_prize)],
        ),
        (
            "このカードをつけているポケモンが使うワザの、相手のバトル場の「ポケモンV」へのダメージは「+30」される。",
            vec![Passive::new(Recipients::This, against_v)],
        ),
    ] {
        assert_eq!(tool_passives(text), expected, "{text}");
    }
}

/// 選んだポケモンにダメカンが無くても選べる。のせる側だけが防がれるので、取り除いてからのせる
/// （上級ガイド p.28）。
#[test]
fn damage_counters_move_from_a_group() {
    let from = Target::Chosen(Var(0));
    let ancient = PokemonFilter::WithTag(CardTag::Ancient);
    let expected = Effect::seq([
        choose(PokemonGroup::Bench(YOU), ancient, 1, Var(0)),
        Effect::RemoveDamageCounters {
            target: from,
            count: Expr::DamageCounters(from),
            store: Var(1),
        },
        Effect::PlaceDamageCounters {
            target: Target::Active(OPP),
            count: Expr::Count(Var(1)),
        },
    ]);
    assert_eq!(
        def(
            "自分のベンチの「古代」のポケモンを1匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。",
            None
        ),
        only_effects(expected)
    );
    // 回復では、ダメカンののっていないポケモンを選べない（上級ガイド p.27）
    let healed = Effect::seq([
        choose(
            PokemonGroup::Bench(YOU),
            PokemonFilter::DamagedWithTag(CardTag::Ancient),
            1,
            Var(0),
        ),
        Effect::Heal {
            target: from,
            amount: c(100),
        },
    ]);
    assert_eq!(
        def(
            "自分のベンチの「古代」のポケモン1匹のHPを「100」回復する。",
            None
        ),
        only_effects(healed)
    );
}

/// 「全員」のダメカンとエネルギーは、ダメージの前に集めたポケモンで数える。
#[test]
fn everyone_in_a_group_is_collected_before_the_damage() {
    let everyone = Target::Chosen(Var(0));
    let collect = |from, tag| {
        Some(Effect::CollectPokemonMatching {
            from,
            filter: PokemonFilter::WithTag(tag),
            store: Var(0),
        })
    };
    let made = def(
        "自分のベンチの「シロナのポケモン」全員にのっているダメカンの数×10ダメージ。",
        times(10),
    );
    let bench = PokemonGroup::Bench(YOU);
    assert_eq!(made.before_damage, collect(bench, owned("シロナ")));
    let counters = Expr::DamageCounters(everyone);
    assert_eq!(made.damage, [opp_active(Expr::Mul(b(c(10)), b(counters)))]);

    let made = def(
        "自分の「ナンジャモのポケモン」全員についている雷エネルギーの数×20ダメージ追加。",
        PLUS,
    );
    let field = PokemonGroup::Field(YOU);
    assert_eq!(made.before_damage, collect(field, owned("ナンジャモ")));
    let energies = Expr::EnergiesOf(everyone, EnergyType::Lightning);
    let bonus = Expr::Mul(b(energies), b(c(20)));
    assert_eq!(made.damage, [opp_active(Expr::Add(b(c(30)), b(bonus)))]);

    let made = def("相手の「ポケモンex・V」全員に、それぞれ100ダメージ。", None);
    let theirs = PokemonGroup::Field(OPP);
    assert_eq!(made.before_damage, collect(theirs, CardTag::ExOrV));
    assert_eq!(made.damage, [DamageSpec::new(everyone, c(100))]);
}

#[test]
fn milled_cards_of_a_group_are_counted() {
    let made = def(
        "自分の山札を上から7枚トラッシュし、その中にある「カスミのポケモン」の枚数×70ダメージ。",
        times(70),
    );
    assert_eq!(
        made.before_damage,
        Some(Effect::DiscardDeckTop {
            player: YOU,
            count: c(7),
            store: Var(0),
        })
    );
    let kind = CardFilter::PokemonWithTag(owned("カスミ"));
    let count = Expr::CountOf(Var(0), kind);
    assert_eq!(made.damage, [opp_active(Expr::Mul(b(c(70)), b(count)))]);
}

/// つける先のポケモンがいなければ、山札を見ず、切らない（公式 Q&A のパチリス「すりすりはつでん」とミュウ）。
#[test]
fn energy_is_attached_to_a_group() {
    let future = PokemonFilter::WithTag(CardTag::Future);
    let field = PokemonGroup::Field(YOU);
    let attach = Effect::when(
        Cond::has_pokemon(field, future),
        Effect::seq([
            cards(
                zone(YOU, CardZone::Deck),
                CardFilter::BasicEnergy,
                up_to(2),
                0,
            ),
            Effect::attach_freely_among(Var(0), field, future, Var(1), Var(2)),
        ]),
    );
    assert_eq!(
        def(
            "自分の山札から基本エネルギーを2枚まで選び、自分の「未来」のポケモンに好きなようにつける。そして山札を切る。",
            None
        ),
        only_effects(attach_then_shuffle(attach))
    );
}

/// 見せた枚数を数え、ダメージのあとに山札にもどす。見せるカードともどすカードの名前が違えば読まない。
#[test]
fn shown_cards_are_counted_and_returned() {
    let text = |returned: &str| {
        format!(
            "自分の手札から「ルナトーン」を好きなだけ相手に見せて、その枚数×100ダメージ追加。\
             その後、見せた「{returned}」を山札にもどして切る。"
        )
    };
    let hand = zone(YOU, CardZone::Hand);
    let named = CardFilter::SameName(LUNATONE);
    let made = def(&text("ルナトーン"), PLUS);
    assert_eq!(
        made.before_damage,
        Some(Effect::seq([
            cards(hand, named, Selection::AnyNumber, 0),
            Effect::Reveal { cards: Var(0) },
        ]))
    );
    let bonus = Expr::Mul(b(Expr::Count(Var(0))), b(c(100)));
    assert_eq!(made.damage, [opp_active(Expr::Add(b(c(30)), b(bonus)))]);
    let put_back = move_to(0, Destination::DeckTop).and_then(Effect::ShuffleDeck { player: YOU });
    assert_eq!(made.effects, Some(put_back));
    assert!(try_def(&text("ソルロック"), PLUS).is_err());
}

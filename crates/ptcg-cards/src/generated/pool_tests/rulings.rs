//! 公式 Q&A と、記述の無いところの扱い。

use super::*;

const RARE_CANDY: &str = "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）";

fn evolve(game: &mut Game, id: CardId) {
    let (card, target) = (game.in_hand(YOU, id), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
}

const VITAL: &str = "自分のポケモン1匹のHPを「150」回復する。このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。";

/// 手札にも山札にももどせないカードも、トラッシュにあるので数える（公式の記述なし）。
#[test]
fn cards_that_stay_in_the_discard_are_counted() {
    const TEXT: &str = "相手のトラッシュにあるグッズの枚数×30ダメージ。";
    let holder = with_text(Some((30, Some(DamageMark::Times))), TEXT);
    let card = trainer(CARD.0, TrainerKind::Item, VITAL);
    let opponent = plain().discard([CARD, ITEM, FIRE]);
    let mut game = place(
        Vec::new(),
        holder,
        card,
        Side::new().active(HOLDER),
        opponent,
    )
    .build();
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 6);
}

/// トラッシュにポケバイタルA しか無くても使え、手札には加えられない（公式 Q&A のダークライVSTAR「スターアビス」）。
#[test]
fn an_ability_can_be_used_with_only_cards_that_stay_in_the_discard() {
    const TEXT: &str = "自分の番に使える。自分のトラッシュからグッズを2枚まで選び、相手に見せて、手札に加える。［対戦中、自分はVSTARパワーを1回しか使えない。］";
    for (in_discard, usable) in [(CARD, true), (FIRE, false)] {
        let card = trainer(CARD.0, TrainerKind::Item, VITAL);
        let you = Side::new().active(HOLDER).discard([in_discard]);
        let mut game = place(Vec::new(), with_ability(TEXT), card, you, plain()).build();
        assert_eq!(ability_offered(&mut game).is_some(), usable);
        if usable {
            activate(&mut game);
            main_phase(&mut game);
            assert!(game.ids(YOU, Zone::Hand).is_empty());
            assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
            assert!(ability_offered(&mut game).is_none());
        }
    }
}

/// あとの種類が、動かせないカードしか無ければ、先の種類から 1 枚は選ぶ。
#[test]
fn kinds_that_only_stay_in_the_discard_are_not_left_to_choose() {
    const TEXT: &str = "自分のトラッシュから「ポケモン」と「ポケモンのどうぐ」と「スタジアム」と「エネルギー」を、それぞれ1枚まで選び、相手に見せて、山札にもどして切る。";
    const NEUTRAL: &str = "おたがいのポケモン（「ルールを持つポケモン」をのぞく）全員は、相手の「ポケモンex・V」からワザのダメージを受けない。このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。";
    let stadium = trainer(FOURTH.0, TrainerKind::Stadium, NEUTRAL);
    let card = trainer(CARD.0, TrainerKind::Supporter, TEXT);
    let you = plain().hand([CARD]).discard([FOURTH, LEAF]);
    let mut game = place(vec![stadium], holder(), card, you, plain()).build();
    game.play(CARD);
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(game.ids(YOU, Zone::Deck), [LEAF]);
}

/// コストでトラッシュしたカードと、使ったカードは選べない（公式 Q&A のダウジングマシン）。
#[effect_test(
    "このカードは、自分の手札を2枚トラッシュしなければ使えない。自分のトラッシュからトレーナーズを1枚選び、相手に見せてから、手札に加える。"
)]
fn trainers_paid_as_the_cost_stay_in_the_discard() {
    const TEXT: &str = "このカードは、自分の手札を2枚トラッシュしなければ使えない。自分のトラッシュからトレーナーズを1枚選び、相手に見せてから、手札に加える。";
    let game = |discard: &[CardId]| {
        let card = trainer(CARD.0, TrainerKind::Item, TEXT);
        let you = plain().hand([CARD, ITEM, SUPPORTER]);
        let you = you.discard(discard.iter().copied());
        place(Vec::new(), holder(), card, you, plain()).build()
    };
    let mut without = game(&[FIRE]);
    let card = without.in_hand(YOU, CARD);
    assert!(!without.offers(Choice::Play { card }));
    let mut game = game(&[TOOL, FIRE]);
    game.play(CARD);
    must_pick(&mut game, ITEM);
    must_pick(&mut game, SUPPORTER);
    assert_eq!(offered(&mut game), [TOOL]);
    must_pick(&mut game, TOOL);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [TOOL]);
}

/// `damage` のワザを、`text` のどうぐをつけた `defender` に使ったあとの、のったダメカンの数とトラッシュした
/// 枚数。
fn against_a_berry(damage: u16, defender: Pokemon, coins: &[CoinFace]) -> (u16, usize) {
    let mut user = named(FIRST, "こうげきするポケモン", 300);
    user.pokemon_type = EnergyType::Psychic;
    user.attacks[0] = attack(Some((damage, None)), "");
    let cards = vec![CardData::Pokemon(user)];
    let card = trainer(
        CARD.0,
        TrainerKind::Tool,
        "このカードをつけているポケモンが、相手の超ポケモンからワザのダメージを受けるとき、そのダメージは「-60」され、このカードをトラッシュする。",
    );
    // ダメージを受けないベンチポケモンのどうぐは、トラッシュしない。
    let opponent = Side::new().active(pokemon(HOLDER).tools([CARD]));
    let opponent = opponent.bench(pokemon(LEAF).tools([CARD]));
    let you = Side::new().active(FIRST);
    let scenario = place(cards, defender, card, you, opponent);
    let mut game = scenario.coins(coins.iter().copied()).build();
    hit(&mut game);
    let discarded = game.ids(OPPONENT, Zone::Discard).len();
    (counters(&game, OPPONENT), discarded)
}

/// ダメージが 0 になってもトラッシュする。もうダメージが無ければ、トラッシュしない（公式 Q&A のウタンのみ）。
#[test]
fn a_berry_is_used_only_when_there_is_damage() {
    assert_eq!(against_a_berry(60, holder(), &[]), (0, 1));
    assert_eq!(against_a_berry(100, holder(), &[]), (4, 1));
    let mut resistant = holder();
    resistant.resistance = Some(Resistance {
        energy_type: EnergyType::Psychic,
        minus: 30,
    });
    assert_eq!(against_a_berry(30, resistant, &[]), (0, 0));
    // 公式の記述なし：ダメージを受けないなら、トラッシュしない。
    let dodging = || {
        with_ability(
            "このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。",
        )
    };
    assert_eq!(against_a_berry(100, dodging(), &[Heads]), (0, 0));
    assert_eq!(against_a_berry(100, dodging(), &[Tails]), (4, 1));
}

/// 進化させたときに使う特性と、進化させたときに働く相手の特性の順番は、進化させたプレイヤーが決める
/// （公式 Q&A のロケット団のデンリュウ）。
#[test]
fn the_evolving_player_orders_the_abilities() {
    for first in [true, false] {
        let mut mine = with_ability(
            "自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手の山札を上から2枚トラッシュする。",
        );
        mine.stage = Stage::Stage1;
        mine.evolves_from = Some("ふつうのポケモン".to_owned());
        let mut impulse = named(FIRST, "いたいポケモン", 300);
        impulse.abilities.push(ability("このポケモンがいるかぎり、相手が手札からポケモンを出して進化させるたび、そのポケモンにダメカンを4個のせる。この効果は、この特性を持つポケモンが何匹いても、重ならない。"));
        let you = plain().hand([HOLDER]);
        let opponent = plain().bench(FIRST);
        let cards = vec![CardData::Pokemon(impulse)];
        let mut game = place(cards, mine, no_card(), you, opponent).build();
        evolve(&mut game, HOLDER);
        assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
        assert_eq!(counters(&game, YOU), 0);
        if !first {
            game.done();
            main_phase(&mut game);
            assert_eq!(counters(&game, YOU), 4);
        }
        let ability = ability_offered(&mut game).unwrap();
        game.apply(ability);
        main_phase(&mut game);
        assert_eq!(counters(&game, YOU), 4);
        assert_eq!(game.ids(OPPONENT, Zone::Deck).len(), 4);
    }
}

/// 「ふしぎなアメ」での進化も止める（公式 Q&A のドータクン）。
#[test]
fn rare_candy_is_stopped_too() {
    for (text, usable) in [
        (
            "次の相手の番、相手は手札からポケモンを出して進化させられない。",
            false,
        ),
        ("", true),
    ] {
        let card = trainer(CARD.0, TrainerKind::Item, RARE_CANDY);
        let you = plain().hand([CARD, STAGE2]).deck([FIRE; 3]);
        let opponent = Side::new().active(HOLDER);
        let user = with_text(Some((30, None)), text);
        let mut game = scenario(user, card, you, opponent).build();
        game.end_turn();
        hit(&mut game);
        let card = game.in_hand(YOU, CARD);
        assert_eq!(game.offers(Choice::Play { card }), usable);
    }
}

/// 手札にもどせないポケモンがきぜつしたら、手札にもどさずにトラッシュする（公式の記述なし）。
#[test]
fn a_pokemon_that_cannot_return_is_discarded_when_knocked_out() {
    for (partner, returned) in [(FIRST, false), (PLAIN, true)] {
        let mut calm = named(FIRST, "とめるポケモン", 300);
        calm.abilities.push(ability("このポケモンがいるかぎり、相手の場のポケモンと、そのポケモンについているすべてのカードは、手札にもどせない。"));
        let you = plain().bench(partner);
        let opponent = Side::new().active(pokemon(HOLDER).counters(15)).bench(LEAF);
        let cards = vec![CardData::Pokemon(calm)];
        let mut game = place(cards, with_ability("このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせず、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）"), no_card(), you, opponent).build();
        hit(&mut game);
        assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
        let hand = game.ids(OPPONENT, Zone::Hand);
        assert_eq!(hand.contains(&HOLDER), returned);
        let discard = game.ids(OPPONENT, Zone::Discard);
        assert_eq!(discard.contains(&HOLDER), !returned);
    }
}

/// バトルポケモンが場を離れたときは、「ベンチにもどるたび」ではない（公式 Q&A のムウマージex）。
#[test]
fn leaving_the_field_is_not_going_to_the_bench() {
    let card = trainer(
        CARD.0,
        TrainerKind::Supporter,
        "自分の場のポケモンを1匹選び、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）",
    );
    let you = plain().bench(LEAF).hand([CARD]);
    let opponent = Side::new().active(HOLDER);
    let mut game = scenario(with_ability("このポケモンがバトル場にいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、新しく出てきたポケモンをこんらんにする。"), card, you, opponent).build();
    game.play(CARD);
    must_pick(&mut game, PLAIN);
    pick(&mut game, LEAF);
    main_phase(&mut game);
    let conditions = game.active(YOU).conditions();
    assert!(!conditions.has(SpecialCondition::Confused));
}

/// ベンチがいっぱいなら使えない（公式 Q&A のテッカニン）。
#[test]
fn a_full_bench_stops_calling_a_pokemon() {
    for (bench, usable) in [(4, true), (5, false)] {
        let mut caller = with_ability(
            "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の山札から「ヌケニン」を1枚選び、ベンチに出す。そして山札を切る。",
        );
        caller.stage = Stage::Stage1;
        caller.evolves_from = Some("ふつうのポケモン".to_owned());
        let you = (0..bench).fold(plain(), |side, _| side.bench(LEAF));
        let you = you.hand([HOLDER]).deck([FIRST, FIRE]);
        let cards = vec![named_card(FIRST, "ヌケニン")];
        let mut game = place(cards, caller, no_card(), you, plain()).build();
        evolve(&mut game, HOLDER);
        assert_eq!(ability_offered(&mut game).is_some(), usable);
    }
}

/// 特性を持つ相手が出せないときも、化石は出せる（公式 Q&A のロケット団のアーボック）。
#[test]
fn a_fossil_can_be_played_while_abilities_are_kept_out() {
    let you = plain().hand([FOSSIL, GIFTED]);
    let opponent = Side::new().active(HOLDER);
    let mut game = scenario(with_ability("このポケモンがバトル場にいるかぎり、相手は手札から特性を持つポケモン（「ロケット団のポケモン」をのぞく）を場に出せない。"), no_card(), you, opponent).build();
    let fossil = game.in_hand(YOU, FOSSIL);
    let choices = game.decision().choices().to_vec();
    assert!(choices.iter().any(|choice| matches!(
        *choice,
        Choice::PlayBasic { card } | Choice::Play { card } if card == fossil
    )));
}

const FREEZING: &str = "次の相手の番、ついているエネルギーが2個以下のポケモン全員は、ワザが使えない。（新しく場に出したポケモンもふくむ。）";

/// 番号が [`FIRST`] の「ミストエネルギー」。
pub(super) fn mist() -> CardData {
    CardData::SpecialEnergy(SpecialEnergy {
        id: FIRST,
        name: "ミストエネルギー".to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンは、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）".to_owned(),
    })
}

/// ワザを受けたときに「ミストエネルギー」がついていたポケモンは、エネルギーが少なくてもワザを使える。あとから
/// つけても、使えるようにはならない（公式 Q&A のトドゼルガ）。
#[test]
fn a_pokemon_protected_when_hit_can_attack_with_few_energies() {
    for protected in [true, false] {
        let user = with_text(Some((60, None)), FREEZING);
        let energies: &[CardId] = if protected { &[FIRST] } else { &[] };
        let active = pokemon(PLAIN).energies(energies.iter().copied());
        let opponent = Side::new().active(active).hand([FIRST]);
        let you = Side::new().active(HOLDER);
        let mut game = place(vec![mist()], user, no_card(), you, opponent).build();
        hit(&mut game);
        let usable = if protected { vec![0] } else { vec![] };
        assert_eq!(game.offered_attacks(), usable);
        let target = game.active(OPPONENT).card();
        attach(&mut game, OPPONENT, FIRST, target);
        assert_eq!(game.offered_attacks(), usable);
    }
}

/// 公式の記述なし：ワザを受けたときに防いだポケモンは、期間が終わるまで効果を受けない。ベンチにもどって
/// 「ミストエネルギー」が無くなっても、進化しても変わらない。
#[test]
fn a_pokemon_protected_when_hit_stays_protected_until_the_period_ends() {
    let switch = trainer(
        CARD.0,
        TrainerKind::Item,
        "自分のバトルポケモンをベンチポケモンと入れ替える。",
    );
    for evolves in [false, true] {
        let user = with_text(Some((60, None)), FREEZING);
        let opponent = Side::new().active(pokemon(PLAIN).energies([FIRST]));
        let opponent = opponent.bench(LEAF).hand([CARD, STAGE1]);
        let you = Side::new().active(HOLDER).deck([FIRE; 3]);
        let mut game = place(vec![mist()], user, switch.clone(), you, opponent).build();
        hit(&mut game);
        let protected = game.active(OPPONENT).card();
        if evolves {
            let card = game.in_hand(OPPONENT, STAGE1);
            game.apply(Choice::Evolve {
                card,
                target: protected,
            });
        } else {
            retreat(&mut game, LEAF);
            assert_eq!(attached(&game, OPPONENT), [0, 0]);
            assert!(game.offered_attacks().is_empty());
            let card = game.in_hand(OPPONENT, CARD);
            game.apply(Choice::Play { card });
            while game.waiting() != (OPPONENT, DecisionKind::MainAction) {
                pick_by(&mut game, OPPONENT, PLAIN);
            }
            assert_eq!(game.active(OPPONENT).card(), protected);
        }
        assert_eq!(game.offered_attacks(), [0]);
    }
}

const CALM: &str = "このポケモンがいるかぎり、相手の場のポケモンと、そのポケモンについているすべてのカードは、手札にもどせない。";

/// 手札にもどせないときも、手札にもどすサポートは使え、カードをトラッシュして終わる（公式 Q&A のミロカロスと
/// フトゥー博士のシナリオ）。
#[test]
fn a_card_that_returns_pokemon_can_be_used_even_if_they_cannot_return() {
    let card = trainer(
        CARD.0,
        TrainerKind::Supporter,
        "自分の場のポケモンを1匹選び、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）",
    );
    let you = plain().bench(pokemon(LEAF).energies([GRASS])).hand([CARD]);
    let opponent = plain().bench(HOLDER);
    let mut game = place(Vec::new(), with_ability(CALM), card, you, opponent).build();
    let card = game.in_hand(YOU, CARD);
    assert!(game.offers(Choice::Play { card }));
    game.apply(Choice::Play { card });
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [0, 1]);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
    assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
}

/// 公式の記述なし：はがしたカードを手札にもどせないときも、上と同じく使え、退化しない。退化できないことは、公式
/// Q&A のミロカロスとクエスパトラ「ミスティックアイ」のとおり。
#[test]
fn a_card_that_devolves_can_be_used_even_if_the_card_cannot_return() {
    let card = trainer(
        CARD.0,
        TrainerKind::Item,
        "自分の進化している超ポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］",
    );
    let you = plain().hand([STAGE1, CARD]).deck([FIRE; 3]);
    let opponent = plain().bench(HOLDER).deck([FIRE; 3]);
    let mut game = place(Vec::new(), with_ability(CALM), card, you, opponent).build();
    game.end_turn();
    game.end_turn();
    evolve(&mut game, STAGE1);
    let card = game.in_hand(YOU, CARD);
    assert!(game.offers(Choice::Play { card }));
    game.apply(Choice::Play { card });
    must_pick(&mut game, STAGE1);
    if game.offers(Choice::No) {
        game.no();
    }
    main_phase(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), STAGE1);
    assert!(!game.ids(YOU, Zone::Hand).contains(&STAGE1));
    assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
}

/// 公式の記述なし：効果で、手札から出すエネルギーをつけられないポケモンにつけようとしたら、つけられない特殊
/// エネルギーと同じくトラッシュする。
#[test]
fn an_energy_the_pokemon_refuses_is_discarded() {
    for (to, bench, discarded) in [(FIRST, 0, 2), (LEAF, 2, 0)] {
        let mut giver = named(FIRST, "つけるポケモン", 300);
        giver.attacks[0] = attack(
            None,
            "自分の手札から「基本超エネルギー」を2枚まで選び、自分のポケモンに好きなようにつける。",
        );
        let user = with_text(
            Some((30, None)),
            "次の相手の番、このワザを受けたポケモンは、手札から出すエネルギーをつけられない。",
        );
        let you = Side::new().active(HOLDER).deck([FIRE; 2]);
        let opponent = Side::new().active(FIRST).bench(LEAF).hand([PSYCHIC; 2]);
        let cards = vec![CardData::Pokemon(giver)];
        let mut game = place(cards, user, no_card(), you, opponent).build();
        hit(&mut game);
        let energy = game.in_hand(OPPONENT, PSYCHIC);
        let active = game.active(OPPONENT).card();
        assert!(!game.offers(Choice::Attach { energy, to: active }));
        game.use_attack(0);
        attach_everything(&mut game, OPPONENT, to);
        game.decision();
        assert_eq!(attached(&game, OPPONENT), [0, bench], "{to:?}");
        assert_eq!(game.ids(OPPONENT, Zone::Discard).len(), discarded);
    }
}

/// ラブトロスV「あいのしゅごしん」。
pub(super) const GUARDIAN: &str = "このポケモンがいるかぎり、超エネルギーがついている自分のポケモン（「ラブトロスV」をのぞく）全員は、相手のポケモンから特性の効果を受けない。";

/// 自身をのぞいて守る特性は、自身の特性がなくなることを防がない（公式 Q&A のガラル マタドガスとラブトロスV）。
#[test]
fn a_pokemon_is_not_protected_by_its_ability_for_others() {
    let mut guardian = named(FIRST, "ラブトロスV", 300);
    guardian.abilities = vec![ability(GUARDIAN), ability(LESS)];
    let guardian = CardData::Pokemon(tagged(guardian, [CardTag::V, CardTag::RuleBox]));
    let taken = [
        "このポケモンがバトル場にいるかぎり、相手の場のポケモンの特性（「かがくへんかガス」をのぞく）は、すべてなくなる。",
        "このポケモンがいるかぎり、おたがいの場のたねポケモンの「ポケモンV」の特性は、すべてなくなる。",
        "このポケモンがバトル場にいるかぎり、おたがいの場の「ルールを持つポケモン」（「未来」のポケモンをのぞく）の特性は、すべてなくなる。",
    ]
    .map(|negates| {
        let you = Side::new().active(HOLDER);
        let opponent = Side::new().active(pokemon(FIRST).energies([PSYCHIC]));
        let cards = vec![guardian.clone()];
        let mut game = place(cards, with_ability(negates), no_card(), you, opponent).build();
        hit(&mut game);
        counters(&game, OPPONENT)
    });
    assert_eq!(taken, [10; 3]);
}

const LESS: &str = "このポケモンが受けるワザのダメージは「-20」される。";

const EMPEROR: &str = "このポケモンがバトル場にいるかぎり、相手の場のたねポケモン（「ルールを持つポケモン」をのぞく）の特性は、すべてなくなる。";
const LOCK: &str = "このポケモンがバトル場にいるかぎり、おたがいの場のたねポケモンの特性（「いたずらロック」をのぞく）は、すべてなくなる。";
/// ラブトロスV。
fn guardian() -> CardData {
    let mut guardian = named(THIRD, "ラブトロスV", 300);
    guardian.abilities = vec![ability(GUARDIAN)];
    CardData::Pokemon(tagged(guardian, [CardTag::V, CardTag::RuleBox]))
}

/// 味方の「あいのしゅごしん」は、特性をなくす相手の特性からも守る（公式 Q&A に直接の答えなし）。守る特性がなくなれば、
/// 守られていた特性もなくなる（公式 Q&A のガラル マタドガスとラブトロスV、クレッフィとラブトロスV）。
#[test]
fn an_ally_guards_abilities_from_being_negated() {
    const RAPID: &str =
        "このポケモンがいるかぎり、相手の場の「れんげき」のポケモンの特性は、すべてなくなる。";
    const GAS: &str = "このポケモンがバトル場にいるかぎり、相手の場のポケモンの特性（「かがくへんかガス」をのぞく）は、すべてなくなる。";
    for (negates, ally, energy, damage) in [
        (RAPID, THIRD, PSYCHIC, 8),
        (RAPID, PLAIN, PSYCHIC, 10),
        (RAPID, THIRD, FIRE, 10),
        (EMPEROR, THIRD, PSYCHIC, 8),
        (GAS, THIRD, PSYCHIC, 10),
        (LOCK, THIRD, PSYCHIC, 10),
    ] {
        let mut guarded = named(FIRST, "まもられるポケモン", 300);
        guarded.abilities.push(ability(LESS));
        let guarded = CardData::Pokemon(tagged(guarded, [CardTag::RapidStrike]));
        let active = pokemon(FIRST).energies([energy]);
        let opponent = Side::new().active(active).bench(ally);
        let you = Side::new().active(HOLDER);
        let cards = vec![guarded, guardian()];
        let mut game = place(cards, with_ability(negates), no_card(), you, opponent).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage, "{negates} {ally:?}");
    }
}

/// 公式 Q&A のヨノワールとラブトロスV：守られたポケモンの「オーロラエネルギー」は、すべてのタイプとしてはたらく。
/// まだ登録していないので、同じように働く「プリズムエネルギー」で確かめる。
#[test]
fn an_ally_guards_special_energies() {
    const PRISM: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。たねポケモンについているなら、すべてのタイプのエネルギー1個ぶんとしてはたらく。";
    const BLEACH: &str = "このポケモンがいるかぎり、おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー1個ぶんとしてはたらく。";
    for (ally, works) in [(THIRD, true), (PLAIN, false)] {
        let mut user = named(FIRST, "まもられるポケモン", 300);
        user.attacks[0].cost = vec![EnergyType::Water];
        let cards = vec![
            CardData::Pokemon(user),
            super::attaching::special(SECOND, "プリズムエネルギー", PRISM),
            guardian(),
        ];
        let you = Side::new().active(pokemon(FIRST).energies([SECOND]));
        let opponent = Side::new().active(HOLDER);
        let holder = with_ability(BLEACH);
        let mut game = place(cards, holder, no_card(), you.bench(ally), opponent).build();
        let choices = game.decision().choices().to_vec();
        let attacks = |choice: &Choice| matches!(choice, Choice::Attack { .. });
        assert_eq!(choices.iter().any(attacks), works, "{ally:?}");
    }
}

/// `player` の `place` 番目（0 はバトル場、1 からはベンチ）のポケモンの、特性が働くかとタイプ。両者に同じに見える。
fn ability_and_types(game: &Game, player: PlayerId, place: usize) -> (bool, Vec<EnergyType>) {
    let [mine, theirs] = [YOU, OPPONENT].map(|me| {
        let view = game.state().observe(me);
        let side = view.player(player);
        let pokemon = side.active().into_iter().chain(side.bench()).nth(place);
        let stats = pokemon.unwrap().stats().unwrap();
        (stats.abilities_active(), stats.types().to_vec())
    });
    assert_eq!(mine, theirs);
    mine
}

fn works(game: &Game, player: PlayerId, place: usize) -> bool {
    ability_and_types(game, player, place).0
}

fn bench_from_hand(game: &mut Game, id: CardId) {
    let card = game.in_hand(YOU, id);
    game.apply(Choice::PlayBasic { card });
    main_phase(game);
}

const WALL: &str = "このポケモンがバトル場にいるかぎり、おたがいの場・手札・トラッシュにあるポケモン（超ポケモンはのぞく）の特性は、すべてなくなる。";

/// 公式 Q&A のエンペルトV とクレッフィ、エンペルトV とソーナンス：対戦準備では、先攻プレイヤーの特性が先に働く。
#[test]
fn the_first_players_ability_starts_first() {
    for rival in [LOCK, WALL] {
        for (turn, expected) in [(3, [true, false]), (2, [false, true])] {
            let mut rival_pokemon = named(FIRST, "あいてのポケモン", 300);
            rival_pokemon.abilities.push(ability(rival));
            // ソーナンスは超ポケモン。エンペルトV は、そうでない。
            rival_pokemon.pokemon_type = EnergyType::Psychic;
            let cards = vec![CardData::Pokemon(rival_pokemon)];
            let you = Side::new().active(HOLDER).deck([FIRE; 3]);
            let opponent = Side::new().active(FIRST);
            let game = place(cards, with_ability(EMPEROR), no_card(), you, opponent);
            let mut game = game.turn(turn).from_turn_start().build();
            main_phase(&mut game);
            let found = [YOU, OPPONENT].map(|player| works(&game, player, 0));
            assert_eq!(found, expected, "{rival} {turn}");
        }
    }
}

/// トラッシュの特性もなくす「がまんのかべ」は、順番で負けて特性がなくなると、トラッシュの特性もなくさない。
#[test]
fn an_ability_that_started_later_does_not_reach_the_discard() {
    const SPROUT: &str = "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。このカードを、自分の手札にもどす。";
    for (turn, usable) in [(3, true), (2, false)] {
        let mut wall = named(FIRST, "ソーナンス", 300);
        wall.pokemon_type = EnergyType::Psychic;
        wall.abilities.push(ability(WALL));
        let mut sprout = named(SECOND, "タマタマ", 60);
        sprout.abilities.push(ability(SPROUT));
        let cards = vec![CardData::Pokemon(wall), CardData::Pokemon(sprout)];
        let you = Side::new().active(HOLDER).deck([FIRE; 3]).discard([SECOND]);
        let opponent = Side::new().active(FIRST);
        let game = place(cards, with_ability(EMPEROR), no_card(), you, opponent);
        let mut game = game.turn(turn).from_turn_start().build();
        main_phase(&mut game);
        let pokemon = game.state().zones(YOU).discard()[0];
        let ability = ptcg_engine::AbilityIndex(0);
        assert_eq!(
            game.offers(Choice::UseAbility { pokemon, ability }),
            usable,
            "{turn}"
        );
    }
}

/// トラッシュからベンチに出た特性は、先攻と後攻に関係なく、前から働いていた特性より後になる。
#[test]
fn an_ability_benched_from_the_discard_starts_later() {
    const RISE: &str = "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、このポケモンにダメカンを3個のせる。";
    const RAPID: &str =
        "このポケモンがいるかぎり、相手の場の「れんげき」のポケモンの特性は、すべてなくなる。";
    for turn in [3, 2] {
        let mut riser = named(FIRST, "ゲンガー", 300);
        riser.abilities = vec![ability(RISE), ability(RAPID)];
        let mut rival = named(SECOND, "サクラビス", 300);
        rival.abilities.push(ability(RAPID));
        let cards = [riser, rival].map(|p| CardData::Pokemon(tagged(p, [CardTag::RapidStrike])));
        let you = plain().discard([FIRST]);
        let opponent = Side::new().active(SECOND);
        let game = place(cards.to_vec(), holder(), no_card(), you, opponent);
        let mut game = game.turn(turn).build();
        let pokemon = game.state().zones(YOU).discard()[0];
        let ability = ptcg_engine::AbilityIndex(0);
        game.apply(Choice::UseAbility { pokemon, ability });
        main_phase(&mut game);
        let bench = game.state().zones(YOU).bench();
        let at = bench.iter().position(|p| p.card() == pokemon).unwrap();
        assert!(!works(&game, YOU, at + 1), "{turn}");
        assert!(works(&game, OPPONENT, 0), "{turn}");
    }
}

/// 公式 Q&A のグズマ、ソーナンス、ケッキング：1 つの効果でおたがいのバトルポケモンが入れ替わるときは、先攻と後攻に
/// 関係なく、先にバトル場に出たほうの特性が残る。
#[test]
fn the_pokemon_switched_in_first_keeps_its_ability() {
    const CATCHER: &str = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、自分のバトルポケモンをベンチポケモンと入れ替える。";
    const WAVE: &str = "自分の番に1回使える。自分のバトルポケモンをベンチポケモンと入れ替える。その後、相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。";
    for turn in [3, 2] {
        for (theirs_first, expected) in [(true, [false, true]), (false, [true, false])] {
            let mut wall = named(FIRST, "ソーナンス", 300);
            wall.pokemon_type = EnergyType::Psychic;
            wall.abilities.push(ability(WALL));
            let mut user = named(SECOND, "ブリムオン", 300);
            user.abilities.push(ability(WAVE));
            let cards = vec![CardData::Pokemon(wall), CardData::Pokemon(user)];
            let you = Side::new().active(SECOND).bench(HOLDER).hand([CARD]);
            let catcher = trainer(CARD.0, TrainerKind::Item, CATCHER);
            let game = place(
                cards,
                with_ability(EMPEROR),
                catcher,
                you,
                plain().bench(FIRST),
            );
            let mut game = game.turn(turn).build();
            if theirs_first {
                game.play(CARD);
            } else {
                let pokemon = game.active(YOU).card();
                let ability = ptcg_engine::AbilityIndex(0);
                game.apply(Choice::UseAbility { pokemon, ability });
            }
            while game.waiting().1 != DecisionKind::MainAction {
                // ブリムオンの効果では、相手も選ぶ。
                let choices = game.decision().choices().to_vec();
                let target = choices.into_iter().find(|&choice| {
                    matches!(choice, Choice::Card(card) if [HOLDER, FIRST].contains(&game.id_of(card)))
                });
                game.apply(target.unwrap());
            }
            let active = [YOU, OPPONENT].map(|player| game.id_of(game.active(player).card()));
            assert_eq!(active, [HOLDER, FIRST]);
            let found = [YOU, OPPONENT].map(|player| works(&game, player, 0));
            assert_eq!(found, expected, "{turn} {theirs_first}");
        }
    }
}

/// 公式 Q&A のルナトーンとサイレントラボ：先に働いていたほうが残る。「ソルロック」があとから出て働き始めるときも、
/// 同じとする（公式 Q&A に直接の答えなし）。
#[test]
fn a_guard_against_stadiums_and_a_stadium_keep_the_one_that_started_first() {
    const LAB: &str = "おたがいの場・手札・トラッシュにあるたねポケモンの特性は、すべてなくなる。";
    for (benched, order, expected) in [
        (vec![FIRST, SECOND], vec![CARD], true),
        (vec![SECOND], vec![CARD, FIRST], false),
        (vec![SECOND], vec![FIRST, CARD], true),
        (vec![FIRST], vec![CARD, SECOND], false),
        (vec![FIRST], vec![SECOND, CARD], true),
    ] {
        let mut moon = named(FIRST, "ルナトーン", 100);
        moon.abilities.push(ability(MOON));
        let cards = vec![CardData::Pokemon(moon), named_card(SECOND, "ソルロック")];
        let you = plain().hand(order.clone());
        let you = benched.iter().fold(you, |side, &id| side.bench(id));
        let lab = trainer(CARD.0, TrainerKind::Stadium, LAB);
        let mut game = place(cards, holder(), lab, you, plain()).build();
        for &id in &order {
            if id == CARD {
                game.play(CARD);
                main_phase(&mut game);
            } else {
                bench_from_hand(&mut game, id);
            }
        }
        let bench = game.state().zones(YOU).bench().iter();
        let at = bench
            .map(|pokemon| game.id_of(pokemon.card()))
            .position(|id| id == FIRST);
        assert_eq!(
            works(&game, YOU, at.unwrap() + 1),
            expected,
            "{benched:?} {order:?}"
        );
    }
}

const MOON: &str = "自分の場に「ソルロック」がいるなら、はたらく。このポケモンがいるかぎり、自分のポケモン全員は、スタジアムの効果を受けない。";

/// 味方の「あいのしゅごしん」に守られて残った「しんげつ」は、ほかの味方をスタジアムから守る。守りどうしが支えあうときは、
/// どちらも守られないとする（どちらも公式 Q&A に直接の答えなし）。
#[test]
fn a_guarded_ability_guards_the_others_from_a_stadium() {
    const TOWER: &str = "おたがいの場の無色ポケモン全員の特性は、すべてなくなる。";
    const COLORLESS: EnergyType = EnergyType::Colorless;
    const GRASS: EnergyType = EnergyType::Grass;
    // [味方、ルナトーン、ラブトロスV] の特性が働くか。
    for (rival, energy, guardian_type, expected) in [
        (PLAIN, PSYCHIC, GRASS, [true, true, true]),
        (HOLDER, PSYCHIC, GRASS, [true, true, true]),
        (HOLDER, FIRE, GRASS, [false, false, true]),
        (PLAIN, PSYCHIC, COLORLESS, [true, true, true]),
        (HOLDER, PSYCHIC, COLORLESS, [false, false, false]),
    ] {
        let mut moon = named(FIRST, "ルナトーン", 100);
        moon.pokemon_type = EnergyType::Psychic;
        moon.abilities.push(ability(MOON));
        let mut ally = named(FOURTH, "みかた", 100);
        ally.pokemon_type = COLORLESS;
        ally.abilities.push(ability(LESS));
        let CardData::Pokemon(mut guardian) = guardian() else {
            unreachable!()
        };
        guardian.pokemon_type = guardian_type;
        let cards = vec![
            CardData::Pokemon(moon),
            // 「エンペラーアイ」の対象にしない。
            CardData::Pokemon(tagged(ally, [CardTag::RuleBox])),
            named_card(SECOND, "ソルロック"),
            CardData::Pokemon(guardian),
        ];
        let opponent = Side::new()
            .active(FOURTH)
            .bench(pokemon(FIRST).energies([energy]))
            .bench(THIRD)
            .bench(SECOND);
        let you = Side::new().active(rival).stadium(CARD);
        let tower = trainer(CARD.0, TrainerKind::Stadium, TOWER);
        let game = place(cards, with_ability(EMPEROR), tower, you, opponent).build();
        let found = [0, 1, 2].map(|place| works(&game, OPPONENT, place));
        assert_eq!(found, expected, "{rival:?} {energy:?} {guardian_type:?}");
    }
}

/// 公式 Q&A のソーナンスとフーパV：先に場にいたフーパV は超と悪のままで、あとから出したフーパV は悪だけになる。
#[test]
fn a_type_added_first_escapes_a_later_negation() {
    const TWO_FACES: &str = "このポケモンは、場にいるかぎり超と悪の2つのタイプになる。";
    let mut hoopa = named(FIRST, "フーパV", 200);
    hoopa.pokemon_type = EnergyType::Darkness;
    hoopa.abilities.push(ability(TWO_FACES));
    let mut wall = with_ability(WALL);
    wall.pokemon_type = EnergyType::Psychic;
    let you = Side::new().active(pokemon(PLAIN).energies([FIRE]));
    let you = you.bench(HOLDER).hand([FIRST; 2]);
    let cards = vec![CardData::Pokemon(hoopa)];
    let mut game = place(cards, wall, no_card(), you, plain()).build();
    bench_from_hand(&mut game, FIRST);
    game.apply(Choice::Retreat);
    while game.waiting().1 != DecisionKind::MainAction {
        let choices = offered(&mut game);
        let id = if choices.contains(&HOLDER) {
            HOLDER
        } else {
            choices[0]
        };
        pick(&mut game, id);
    }
    assert!(works(&game, YOU, 0));
    bench_from_hand(&mut game, FIRST);
    let bench = game.state().zones(YOU).bench().iter();
    let ids: Vec<CardId> = bench.map(|pokemon| game.id_of(pokemon.card())).collect();
    let hoopas: Vec<_> = (1..)
        .zip(ids)
        .filter(|&(_, id)| id == FIRST)
        .map(|(place, _)| {
            let (works, types) = ability_and_types(&game, YOU, place);
            (works, types.len())
        })
        .collect();
    assert_eq!(hoopas, [(true, 2), (false, 1)]);
}

const PIT: &str = "このポケモンがいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、そのポケモンにダメカンを2個のせる。";

/// ブロスターがもどるとき、ディンルーexとロケット団のダグトリオがいれば、特性を先に使うかを持ち主が選ぶ（この組み合わせの
/// 公式 Q&A は無い。メテノとマイナンなどと同じにする）。サーファーで引くのは、どちらよりも先（公式 Q&A のサーファー）。
#[test]
fn the_owner_orders_an_ability_for_returning_and_the_opponents_effect() {
    const RELOAD: &str = "自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。自分の手札から「基本水エネルギー」を2枚まで選び、このポケモンにつける。";
    const SURFER: &str = "自分のバトルポケモンをベンチポケモンと入れ替える。その後、自分の手札が5枚になるように、山札を引く。";
    const CURSE: &str = "このポケモンがバトル場にいるかぎり、相手の場のダメカンがのっているポケモン（ポケモンexをのぞく）の特性は、すべてなくなる。";
    for uses in [true, false] {
        let with = |id, name, text| {
            let mut card = named(id, name, 300);
            card.abilities.push(ability(text));
            CardData::Pokemon(card)
        };
        let cards = vec![with(FIRST, "ロック", CURSE), with(SECOND, "あな", PIT)];
        let surfer = trainer(CARD.0, TrainerKind::Supporter, SURFER);
        let you = Side::new().active(HOLDER).bench(PLAIN).hand([CARD, WATER]);
        let opponent = Side::new().active(FIRST).bench(SECOND);
        let you = you.deck([FIRE; 6]);
        let mut game = place(cards, with_ability(RELOAD), surfer, you, opponent).build();
        game.play(CARD);
        answer(&mut game, &[PLAIN]);
        assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
        assert_eq!(game.ids(YOU, Zone::Hand).len(), 5);
        assert_eq!(on_bench(&game, YOU), [0]);
        if uses {
            activate(&mut game);
            answer(&mut game, &[WATER]);
        } else {
            game.done();
        }
        main_phase(&mut game);
        assert_eq!(on_bench(&game, YOU), [2]);
        assert_eq!(attached(&game, YOU), [0, usize::from(uses)]);
        assert!(ability_offered(&mut game).is_none());
    }
}

/// 残り HP が 20 のイルカマンは、ダメカンがのる前にイルカマンexと入れ替えれば、きぜつしない。スパイクタウンでも同じ。
#[test]
fn a_pokemon_can_be_replaced_before_it_is_knocked_out_by_returning() {
    const CHANGE: &str = "自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。自分の山札から「イルカマンex」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。そして山札を切る。";
    const TOWN: &str = "おたがいのプレイヤーは、自分の番に、自分のバトルポケモンがベンチにもどるたび、ベンチにもどったポケモンにダメカンを2個のせる。";
    for (stadium, uses) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut holder = with_ability(CHANGE);
        holder.hp = Hp(100);
        holder.retreat = RetreatCost(0);
        let mut pit = named(SECOND, "あな", 300);
        pit.abilities.push(ability(PIT));
        let cards = vec![named_card(FIRST, "イルカマンex"), CardData::Pokemon(pit)];
        let town = trainer(CARD.0, TrainerKind::Stadium, TOWN);
        let you = Side::new().active(pokemon(HOLDER).counters(8)).bench(PLAIN);
        let you = you.deck([FIRST, FIRE]);
        let (you, opponent) = if stadium {
            (you.stadium(CARD), plain())
        } else {
            (you, plain().bench(SECOND))
        };
        let mut game = place(cards, holder, town, you, opponent).build();
        game.apply(Choice::Retreat);
        while game.waiting().1 != DecisionKind::DeclaredAbility {
            pick(&mut game, PLAIN);
        }
        if uses {
            activate(&mut game);
            answer(&mut game, &[FIRST]);
            main_phase(&mut game);
            assert_eq!(on_bench(&game, YOU), [10]);
        } else {
            game.done();
            let take = DecisionKind::TakePrize { count: 1 };
            assert_eq!(game.waiting(), (OPPONENT, take));
        }
    }
}

const ENERGY_TYPE: &str = "このポケモンは、このポケモンについている基本エネルギーと同じタイプになる。（2種類以上のタイプの基本エネルギーがついているなら、それぞれのタイプになる。）";
const GRASS_AND_FIRE: &str = "このポケモンは、場にいるかぎり草と炎の2つのタイプになる。";
const BENCH_TYPES: &str = "このポケモンは、場にいるかぎりもとのタイプに加え、自分のベンチポケモン全員と同じタイプも持つ。（2種類以上のタイプのポケモンがいるなら、それぞれのタイプも持つ。）";
const COLORLESS: EnergyType = EnergyType::Colorless;
const GRASS_TYPE: EnergyType = EnergyType::Grass;
const FIRE_TYPE: EnergyType = EnergyType::Fire;

/// `text` の特性を持つ `pokemon_type` のポケモン。
fn typed(text: &str, pokemon_type: EnergyType) -> Pokemon {
    let mut pokemon = with_ability(text);
    pokemon.pokemon_type = pokemon_type;
    pokemon
}

/// 相手の [`SECOND`] に「メモリーカプセル」がついていて、`negated` ポケモンの特性をなくす場面。
fn awakened(mut more: Vec<CardData>, holder: Pokemon, negated: &str, you: Side) -> Game {
    let text = format!(
        "このポケモンに「メモリーカプセル」がついているなら、おたがいの場の{negated}ポケモンの特性は、すべてなくなる。"
    );
    let mut capsule = trainer(CARD.0, TrainerKind::Tool, NOT_TESTED);
    if let CardData::Trainer(capsule) = &mut capsule {
        capsule.name = "メモリーカプセル".to_owned();
    }
    let mut awakening = named(SECOND, "めざめるポケモン", 300);
    awakening.abilities.push(ability(&text));
    more.push(CardData::Pokemon(awakening));
    let opponent = Side::new().active(pokemon(SECOND).tools([CARD]));
    place(more, holder, capsule, you, opponent).build()
}

/// 公式 Q&A のカクレオンとブースター：基本草エネルギーがついて草になっていたカクレオンは、特性がなくなって無色に
/// もどる。もどって条件から外れても、なくなったまま。「ダブルタイプ」で足したタイプに当たるときも同じとする
/// （公式の記述なし）。
#[test]
fn an_ability_that_changes_the_type_is_negated_by_the_new_type() {
    for (text, printed, negated, expected) in [
        (ENERGY_TYPE, COLORLESS, "草", (false, vec![COLORLESS])),
        (ENERGY_TYPE, COLORLESS, "炎", (true, vec![GRASS_TYPE])),
        // 公式 Q&A のスコヴィランとブースター。
        (GRASS_AND_FIRE, GRASS_TYPE, "草", (false, vec![GRASS_TYPE])),
        (GRASS_AND_FIRE, GRASS_TYPE, "炎", (false, vec![GRASS_TYPE])),
        (
            GRASS_AND_FIRE,
            GRASS_TYPE,
            "水",
            (true, vec![GRASS_TYPE, FIRE_TYPE]),
        ),
    ] {
        let you = Side::new().active(pokemon(HOLDER).energies([GRASS]));
        let you = you.hand([GRASS, LEAF]);
        let mut game = awakened(Vec::new(), typed(text, printed), negated, you);
        main_phase(&mut game);
        assert_eq!(ability_and_types(&game, YOU, 0), expected, "{negated}");
        let to = game.active(YOU).card();
        attach(&mut game, YOU, GRASS, to);
        bench_from_hand(&mut game, LEAF);
        assert_eq!(ability_and_types(&game, YOU, 0), expected, "{negated}");
    }
}

/// あとからつけたエネルギーのタイプで当たるときも、特性がなくなる。
#[test]
fn an_energy_attached_later_can_make_the_negation_reach() {
    let you = Side::new().active(pokemon(HOLDER).energies([FIRE]));
    let holder = typed(ENERGY_TYPE, COLORLESS);
    let mut game = awakened(Vec::new(), holder, "草", you.hand([GRASS]));
    main_phase(&mut game);
    assert_eq!(ability_and_types(&game, YOU, 0), (true, vec![FIRE_TYPE]));
    let to = game.active(YOU).card();
    attach(&mut game, YOU, GRASS, to);
    assert_eq!(ability_and_types(&game, YOU, 0), (false, vec![COLORLESS]));
}

const TOWER: &str = "おたがいの場の無色ポケモン全員の特性は、すべてなくなる。";

/// 無色ポケモンの特性をなくすスタジアムと「いろいろへんげ」は、先に働いていたほうが残る（ソーナンスとフーパV の
/// 公式 Q&A に合わせた）。
#[test]
fn a_changed_type_and_a_stadium_keep_the_one_that_started_first() {
    for (energies, tower_first, expected) in [
        (vec![GRASS], false, (true, vec![GRASS_TYPE])),
        (vec![], false, (false, vec![COLORLESS])),
        (vec![], true, (false, vec![COLORLESS])),
    ] {
        let tower = trainer(CARD.0, TrainerKind::Stadium, TOWER);
        let mut you = plain().hand([CARD, FIRST, GRASS, LEAF]);
        if !tower_first {
            you = plain()
                .hand([CARD, GRASS, LEAF])
                .bench(pokemon(FIRST).energies(energies));
        }
        let mut chameleon = typed(ENERGY_TYPE, COLORLESS);
        chameleon.id = FIRST;
        chameleon.name = "カクレオン".to_owned();
        let cards = vec![CardData::Pokemon(chameleon)];
        let mut game = place(cards, holder(), tower, you, plain()).build();
        if !tower_first {
            // 場に出ている特性を、働き始めた順の列に入れる。
            bench_from_hand(&mut game, LEAF);
        }
        game.play(CARD);
        main_phase(&mut game);
        if tower_first {
            bench_from_hand(&mut game, FIRST);
        }
        let to = game.bench(YOU, 0).card();
        attach(&mut game, YOU, GRASS, to);
        assert_eq!(ability_and_types(&game, YOU, 1), expected, "{tower_first}");
    }
}

/// 「がまんのかべ」より先に超になっていたカクレオンは残り、あとから出したカクレオンは、超エネルギーをつけても
/// 無色のまま（公式 Q&A のソーナンスとフーパV に合わせた）。
#[test]
fn a_type_from_energies_escapes_only_a_later_negation() {
    let mut chameleon = typed(ENERGY_TYPE, COLORLESS);
    chameleon.id = FIRST;
    chameleon.name = "カクレオン".to_owned();
    let you = Side::new().active(pokemon(PLAIN).energies([FIRE]));
    let you = you.bench(HOLDER).bench(pokemon(FIRST).energies([PSYCHIC]));
    let cards = vec![CardData::Pokemon(chameleon)];
    let wall = typed(WALL, EnergyType::Psychic);
    let you = you.hand([FIRST, PSYCHIC, LEAF]);
    let mut game = place(cards, wall, no_card(), you, plain()).build();
    // 場に出ている特性を、働き始めた順の列に入れる。
    bench_from_hand(&mut game, LEAF);
    let early = game.bench(YOU, 1).card();
    retreat(&mut game, HOLDER);
    main_phase(&mut game);
    bench_from_hand(&mut game, FIRST);
    let bench = game.state().zones(YOU).bench().iter();
    let bench: Vec<CardIdx> = bench.map(|pokemon| pokemon.card()).collect();
    let at = |id: CardIdx| 1 + bench.iter().position(|&card| card == id).unwrap();
    let late = *bench.last().unwrap();
    attach(&mut game, YOU, PSYCHIC, late);
    let psychic = vec![EnergyType::Psychic];
    assert_eq!(ability_and_types(&game, YOU, at(early)), (true, psychic));
    assert_eq!(
        ability_and_types(&game, YOU, at(late)),
        (false, vec![COLORLESS])
    );
}

/// 「シンクロボディ」は、ベンチの特性が決まってからのタイプで判定する（公式の記述なし）。
#[test]
fn types_of_the_bench_are_read_after_the_bench_is_negated() {
    for (benched, negated, expected) in [
        // 「ダブルタイプ」の炎は、同じ効果でなくなる。
        (FIRST, "炎", (true, vec![COLORLESS, GRASS_TYPE])),
        (FIRST, "草", (false, vec![COLORLESS])),
        (LEAF, "草", (false, vec![COLORLESS])),
        (LEAF, "炎", (true, vec![COLORLESS, GRASS_TYPE])),
    ] {
        let mut double = typed(GRASS_AND_FIRE, GRASS_TYPE);
        double.id = FIRST;
        double.name = "スコヴィラン".to_owned();
        let you = Side::new().active(HOLDER).bench(benched);
        let holder = typed(BENCH_TYPES, COLORLESS);
        let mut game = awakened(vec![CardData::Pokemon(double)], holder, negated, you);
        main_phase(&mut game);
        assert_eq!(
            ability_and_types(&game, YOU, 0),
            expected,
            "{benched:?} {negated}"
        );
    }
}

/// 公式 Q&A の「シンクロボディ」と「監視塔」：ベンチのタイプを足しても無色のままなので、特性がなくなる。
#[test]
fn types_added_from_the_bench_do_not_escape_a_stadium() {
    let tower = trainer(CARD.0, TrainerKind::Stadium, TOWER);
    let you = Side::new().active(HOLDER).bench(LEAF).hand([CARD]);
    let holder = typed(BENCH_TYPES, COLORLESS);
    let mut game = place(Vec::new(), holder, tower, you, plain()).build();
    main_phase(&mut game);
    let both = vec![COLORLESS, GRASS_TYPE];
    assert_eq!(ability_and_types(&game, YOU, 0), (true, both));
    game.play(CARD);
    main_phase(&mut game);
    assert_eq!(ability_and_types(&game, YOU, 0), (false, vec![COLORLESS]));
}

//! ポケモンとして場に出す化石と、ワザが書かれている「ポケモンのどうぐ」が、対戦で働くことのテスト（#227）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    AttackIndex, CardId, CardTags, Choice, CoinFace, CoinFace::Heads, CoinFace::Tails,
    DamageCounters, DamageMark, DecisionKind, Destination, Effect, EnergyType, GameState, Hp,
    NewActiveReason, Outcome, PlayerId, PlayerSpec, PokemonFilter, PokemonGroup, RetreatCost,
    SpecialCondition, Stage, StepResult, Target, TrainerKind, Var, Weakness, WeaknessModifier,
    Zone,
};

use super::more_tests::{ability_of, assert_main, basic_energy, card_of, choose, offered};
use crate::data::{CardData, Fossil, Pokemon, SpecialEnergy};
use crate::testing::{NOT_TESTED, ability, attack, basic, db, trainer};

/// 50 ダメージのワザを持つ、HP 200 の炎ポケモン。
const FIGHTER: CardId = CardId(1);
/// 確かめる特性を持つ、HP 200 の炎ポケモン。
const USER: CardId = CardId(2);
/// 確かめる特性を持つ「ふるい化石」。
const FOSSIL: CardId = CardId(3);
/// 「ふるい化石」から進化する。50 ダメージのワザを持つ。
const STAGE1: CardId = CardId(4);
/// `STAGE1` から進化する。
const STAGE2: CardId = CardId(5);
/// 確かめる効果文のトレーナーズ。
const CARD: CardId = CardId(6);
/// 確かめるワザが書かれているどうぐ。
const MACHINE: CardId = CardId(7);
/// 「ポケモンのどうぐ」の効果をなくすスタジアム。
const JAMMER: CardId = CardId(8);
/// 相手がグッズを出せなくなるポケモン。
const LOCKER: CardId = CardId(9);
const FIRE: CardId = CardId(10);
const FIGHTING: CardId = CardId(11);
/// 特殊エネルギー。
const SPECIAL: CardId = CardId(12);
/// 特性「おまつりおんど」の文を持つポケモンと、その会場。
const DANCER: CardId = CardId(13);
const FESTIVAL: CardId = CardId(14);
/// 相手のバトルポケモンが持つワザを使うポケモン。
const COPIER: CardId = CardId(15);

const FOSSIL_TEXT: &str = "このカードは、HP60の無色タイプのたねポケモンとして、場に出せる。このカードは、特殊状態にならず、にげられない。\n自分の番の中でなら、場に出ているこのカードをトラッシュできる。";
const MACHINE_TEXT: &str = "このカードをつけているポケモンは、このカードに書かれているワザを使える。［ワザを使うためのエネルギーは必要。］\nポケモンについているこのカードは、自分の番の終わりにトラッシュする。";
const KEPT_TEXT: &str = "このカードをつけているポケモンは、このカードに書かれているワザを使える。［ワザを使うためのエネルギーは必要。］";

/// 場面で変える文。
#[derive(Clone, Copy)]
struct Texts {
    fossil: &'static str,
    user: &'static str,
    card: (TrainerKind, &'static str),
    machine: &'static str,
    /// どうぐに書かれているワザ。
    attack: (Option<u16>, &'static str),
}

const NOTHING: Texts = Texts {
    fossil: "このポケモンは、相手のポケモンが使うワザの効果を受けない。",
    user: "このポケモンは特殊状態にならない。",
    card: (TrainerKind::Item, ""),
    machine: MACHINE_TEXT,
    attack: (Some(100), ""),
};

fn evolution(id: CardId, name: &str, stage: Stage, from: &str) -> Pokemon {
    let mut pokemon = basic(id.0, name, 200);
    pokemon.stage = stage;
    pokemon.evolves_from = Some(from.to_owned());
    pokemon.attacks.push(attack(Some((50, None)), ""));
    pokemon
}

fn cards(texts: Texts) -> Vec<CardData> {
    let fighter = |id: CardId, name: &str| {
        let mut fighter = basic(id.0, name, 200);
        fighter.attacks.push(attack(Some((50, None)), ""));
        fighter
    };
    let with_ability = |id: CardId, name: &str, text: &str| {
        let mut pokemon = fighter(id, name);
        pokemon.abilities.push(ability(text));
        CardData::Pokemon(pokemon)
    };
    let mut fossil = trainer(FOSSIL.0, TrainerKind::Item, FOSSIL_TEXT);
    let mut machine = trainer(MACHINE.0, TrainerKind::Tool, texts.machine);
    if let (CardData::Trainer(fossil), CardData::Trainer(machine)) = (&mut fossil, &mut machine) {
        fossil.name = "ふるい化石".to_owned();
        fossil.fossil = Some(Fossil {
            hp: Hp(60),
            pokemon_type: EnergyType::Colorless,
            abilities: vec![ability(texts.fossil)],
        });
        let (damage, text) = texts.attack;
        let mut written = attack(damage.map(|damage| (damage, None)), text);
        written.name = "どうぐのワザ".to_owned();
        written.cost = vec![EnergyType::Colorless];
        machine.attacks.push(written);
    }
    let mut festival = trainer(FESTIVAL.0, TrainerKind::Stadium, NOT_TESTED);
    if let CardData::Trainer(festival) = &mut festival {
        festival.name = "お祭り会場".to_owned();
    }
    let mut copier = basic(COPIER.0, "まねる", 200);
    copier.attacks.push(attack(
        None,
        "相手のバトルポケモンが持つワザを1つ選び、このワザとして使う。",
    ));
    let mut fighter_card = fighter(FIGHTER, "たたかう");
    fighter_card.weakness = Some(Weakness {
        energy_type: EnergyType::Fire,
        modifier: WeaknessModifier::Times(2),
    });
    vec![
        CardData::Pokemon(fighter_card),
        with_ability(USER, "ためす", texts.user),
        fossil,
        CardData::Pokemon(evolution(STAGE1, "ふっかつ", Stage::Stage1, "ふるい化石")),
        CardData::Pokemon(evolution(STAGE2, "おおきい", Stage::Stage2, "ふっかつ")),
        trainer(CARD.0, texts.card.0, texts.card.1),
        machine,
        trainer(
            JAMMER.0,
            TrainerKind::Stadium,
            "おたがいのポケモン全員についている「ポケモンのどうぐ」の効果は、すべてなくなる。",
        ),
        with_ability(
            LOCKER,
            "とめる",
            "このポケモンがバトル場にいるかぎり、相手は手札からグッズを出して使えない。",
        ),
        basic_energy(FIRE, "炎", EnergyType::Fire),
        basic_energy(FIGHTING, "闘", EnergyType::Fighting),
        CardData::SpecialEnergy(SpecialEnergy {
            id: SPECIAL,
            name: "ふつうのエネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: NOT_TESTED.to_owned(),
        }),
        with_ability(
            DANCER,
            "おどる",
            "場に「お祭り会場」が出ているなら、このポケモンは、持っているワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）",
        ),
        festival,
        CardData::Pokemon(copier),
    ]
}

fn scenario(texts: Texts, you: Side, opponent: Side) -> Scenario {
    Scenario::new(db(cards(texts)))
        .turn(3)
        .you(you)
        .opponent(opponent)
}

fn side() -> Side {
    Side::new().prizes([FIRE; 6]).deck([FIRE; 9])
}

fn foe() -> Side {
    side().active(FIGHTER)
}

fn play_fossil(game: &Game) -> Choice {
    let card = game.in_hand(YOU, FOSSIL);
    Choice::PlayBasic { card }
}

fn discard(game: &Game, player: PlayerId) -> Choice {
    let pokemon = game.active(player).card();
    Choice::DiscardFossil { pokemon }
}

/// 手札の `into` を、`player` の場のポケモン `pokemon` にのせる行動。
fn evolve(game: &Game, into: CardId, pokemon: ptcg_engine::CardIdx) -> Choice {
    let card = game.in_hand(YOU, into);
    Choice::Evolve {
        card,
        target: pokemon,
    }
}

/// 使えるどうぐのワザ。
fn tool_attack(game: &mut Game) -> Option<Choice> {
    let choices = game.decision().choices().to_vec();
    choices.into_iter().find(|choice| {
        matches!(choice, Choice::AttackOf { attack: AttackIndex(0), card }
            if game.id_of(*card) == MACHINE)
    })
}

/// 次の判断まで進めたあとの、バトルポケモンのダメカンの数。
fn counters(game: &mut Game, player: PlayerId) -> u16 {
    game.decision();
    game.damage_counters(player).0
}

// --- 化石 ---

/// グッズを出せる番に、ベンチの空きへたねポケモンとして出す（公式 Q&A の「めずらしい化石」）。
#[effect_test(
    "このカードは、HP60の無色タイプのたねポケモンとして、場に出せる。このカードは、特殊状態にならず、にげられない。自分の番の中でなら、場に出ているこのカードをトラッシュできる。"
)]
fn a_fossil_is_put_on_the_bench_from_the_hand() {
    let you = || side().active(FIGHTER).hand([FOSSIL, STAGE1]);
    let mut game = scenario(NOTHING, you(), foe()).build();
    let choice = play_fossil(&game);
    game.apply(choice);
    let fossil = game.bench(YOU, 0).card();
    assert_eq!(game.id_of(fossil), FOSSIL);
    // 出した番には進化できず、次の自分の番に進化できる。
    let choice = evolve(&game, STAGE1, fossil);
    assert!(!game.offers(choice));
    assert!(game.offers(Choice::DiscardFossil { pokemon: fossil }));
    game.end_turn();
    // 相手の番には、トラッシュできない。
    assert!(!game.offers(Choice::DiscardFossil { pokemon: fossil }));
    game.end_turn();
    game.apply(choice);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), STAGE1);

    let mut full = scenario(
        NOTHING,
        (0..5).fold(you(), |you, _| you.bench(FIGHTER)),
        foe(),
    )
    .build();
    let choice = play_fossil(&full);
    assert!(!full.offers(choice), "ベンチに空きが無い");

    let mut locked = scenario(NOTHING, you(), side().active(LOCKER)).build();
    let choice = play_fossil(&locked);
    assert!(!locked.offers(choice), "グッズを出せない");
}

/// 対戦準備では出せず、化石だけの手札は引き直しになる（公式 Q&A の「めずらしい化石」）。
#[test]
fn a_fossil_is_not_put_out_during_setup() {
    let deck = |basics: usize| {
        let fossils = std::iter::repeat_n(FOSSIL, 60 - basics);
        fossils.chain(vec![FIGHTER; basics]).collect::<Vec<_>>()
    };
    let (mut setups, mut mulligans) = (0, 0);
    for seed in 0..20 {
        let cards = db(cards(NOTHING));
        let mut state = GameState::new(cards, [deck(8), deck(8)], [seed; 32]).unwrap();
        loop {
            let StepResult::Decision(decision) = state.step() else {
                panic!("準備の途中で止まった");
            };
            let kind = decision.kind();
            if kind == DecisionKind::MainAction {
                break;
            }
            mulligans += usize::from(matches!(kind, DecisionKind::MulliganExtraDraw { .. }));
            if matches!(kind, DecisionKind::SetupActive | DecisionKind::SetupBench) {
                setups += 1;
                let cards = decision.choices().iter().copied().filter_map(card_of);
                for card in cards {
                    assert_eq!(state.card(card).unwrap().id(), FIGHTER);
                }
            }
            state.apply(decision.choices()[0]).unwrap();
        }
    }
    assert!(setups >= 40 && mulligans > 0, "{setups} {mulligans}");
}

/// 1 進化をとばして、2 進化ポケモンに進化できる。
#[test]
fn a_rare_candy_evolves_a_fossil() {
    let candy = "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）";
    let texts = Texts {
        card: (TrainerKind::Item, candy),
        ..NOTHING
    };
    let you = side().active(FIGHTER).bench(FOSSIL).hand([CARD, STAGE2]);
    let mut game = scenario(texts, you, foe()).build();
    game.play(CARD);
    while game.waiting().1 != DecisionKind::MainAction {
        let choice = game.decision().choices().first().copied();
        game.apply(choice.unwrap());
    }
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), STAGE2);
}

/// 特殊状態にならず、エネルギーがついていても、にげられない。エネルギーとどうぐはつけられる。
#[test]
fn a_fossil_has_no_conditions_and_cannot_retreat() {
    let you = side()
        .active(pokemon(FOSSIL).energies([FIRE; 3]))
        .bench(FIGHTER)
        .hand([FIRE, MACHINE]);
    let mut game = scenario(NOTHING, you, foe()).build();
    let pokemon = game.active(YOU).card();
    assert!(!game.offers(Choice::Retreat));
    let [energy, tool] = [FIRE, MACHINE].map(|id| game.in_hand(YOU, id));
    game.apply(Choice::Attach {
        energy,
        to: pokemon,
    });
    game.apply(Choice::AttachTool { tool, to: pokemon });
    assert_eq!(game.active(YOU).energies().len(), 4);
    game.resolve(ptcg_engine::Effect::apply_condition(
        ptcg_engine::Target::Active(ptcg_engine::PlayerSpec::You),
        SpecialCondition::Poisoned,
    ));
    assert!(
        !game
            .active(YOU)
            .conditions()
            .has(SpecialCondition::Poisoned)
    );
    // どうぐに書かれているワザは使える。
    let choice = tool_attack(&mut game).unwrap();
    game.apply(choice);
    assert_eq!(counters(&mut game, OPPONENT), 10);
}

/// 自分でトラッシュしてもサイドはとられず、ついているカードもトラッシュする。
#[test]
fn a_discarded_fossil_gives_no_prize() {
    let you = side()
        .active(pokemon(FOSSIL).energies([FIRE]).tools([MACHINE]))
        .bench(FIGHTER);
    let mut game = scenario(NOTHING, you, foe()).build();
    let choice = discard(&game, YOU);
    game.apply(choice);
    assert_eq!(
        game.waiting(),
        (
            YOU,
            DecisionKind::NewActive {
                reason: NewActiveReason::KnockedOut
            }
        )
    );
    choose(&mut game, FIGHTER);
    // 番は続く。
    assert_main(&mut game, YOU);
    let mut discarded = game.ids(YOU, Zone::Discard);
    discarded.sort();
    assert_eq!(discarded, [FOSSIL, MACHINE, FIRE]);
    assert_eq!(game.ids(OPPONENT, Zone::Prizes).len(), 6);
}

/// 場のポケモンがいなくなれば負ける。
#[test]
fn discarding_the_only_fossil_loses_the_game() {
    let mut game = scenario(NOTHING, side().active(FOSSIL), foe()).build();
    let choice = discard(&game, YOU);
    game.apply(choice);
    assert_eq!(game.outcome(), Outcome::Win(OPPONENT));
}

/// きぜつすれば、相手はサイドを 1 枚とる。
#[test]
fn a_knocked_out_fossil_gives_one_prize() {
    let foe = side().active(FOSSIL).bench(FIGHTER);
    let you = side().active(pokemon(FIGHTER).energies([FIRE]).tools([MACHINE]));
    let mut game = scenario(NOTHING, you, foe).build();
    let choice = tool_attack(&mut game).unwrap();
    game.apply(choice);
    game.take_prize(0);
    choose(&mut game, FIGHTER);
    assert_eq!(game.ids(YOU, Zone::Prizes).len(), 5);
    assert!(game.ids(OPPONENT, Zone::Discard).contains(&FOSSIL));
}

/// 山札とトラッシュではグッズなので、ポケモンを選ぶ効果では選べない（公式 Q&A の「めずらしい化石」）。
#[test]
fn a_fossil_outside_the_field_is_an_item() {
    let nest = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。";
    let stretcher =
        "自分のトラッシュからポケモンまたは基本エネルギーを1枚選び、相手に見せて、手札に加える。";
    for text in [nest, stretcher] {
        let texts = Texts {
            card: (TrainerKind::Item, text),
            ..NOTHING
        };
        let pile = [FOSSIL, FIGHTER, STAGE1];
        let you = Side::new().prizes([FIRE; 6]).active(FIGHTER).hand([CARD]);
        let mut game = scenario(texts, you.deck(pile).discard(pile), foe()).build();
        game.play(CARD);
        let offered = offered(&mut game);
        assert!(offered.contains(&FIGHTER) && !offered.contains(&FOSSIL));
    }
}

/// 回復でき、場ではたねポケモンに数える。
#[test]
fn a_fossil_in_play_is_healed_as_a_pokemon() {
    let potion = "自分のポケモン1匹のHPを「30」回復する。";
    let texts = Texts {
        card: (TrainerKind::Item, potion),
        ..NOTHING
    };
    let you = side().active(pokemon(FOSSIL).counters(4)).hand([CARD]);
    let mut game = scenario(texts, you, foe()).build();
    game.play(CARD);
    if game.waiting().1 != DecisionKind::MainAction {
        choose(&mut game, FOSSIL);
    }
    assert_eq!(counters(&mut game, YOU), 1);
}

// --- 化石と、化石から進化するポケモンの特性 ---

/// 場にあるスタジアムは、そのまま残る。
#[effect_test("このポケモンがバトル場にいるかぎり、相手は手札からスタジアムを出せない。")]
fn an_active_fossil_stops_stadiums() {
    let texts = Texts {
        fossil: "このポケモンがバトル場にいるかぎり、相手は手札からスタジアムを出せない。",
        ..NOTHING
    };
    for (foe, playable) in [
        (side().active(FOSSIL).bench(FIGHTER), false),
        (side().active(FIGHTER).bench(FOSSIL), true),
    ] {
        let you = side().active(FIGHTER).hand([JAMMER]);
        let mut game = scenario(texts, you, foe).build();
        let card = game.in_hand(YOU, JAMMER);
        assert_eq!(game.offers(Choice::Play { card }), playable);
    }
}

#[effect_test("このポケモンがバトル場にいるかぎり、相手のバトルポケモンは、にげられない。")]
fn the_opponents_active_pokemon_cannot_retreat() {
    let texts = Texts {
        user: "このポケモンがバトル場にいるかぎり、相手のバトルポケモンは、にげられない。",
        ..NOTHING
    };
    for (foe, retreats) in [
        (side().active(USER), false),
        (side().active(FIGHTER).bench(USER), true),
    ] {
        let you = side()
            .active(pokemon(FIGHTER).energies([FIRE]))
            .bench(FIGHTER);
        let mut game = scenario(texts, you, foe).build();
        assert_eq!(game.offers(Choice::Retreat), retreats);
    }
}

/// 弱点の無いポケモンには、弱点を作らない。
#[effect_test(
    "このポケモンがいるかぎり、相手のバトルポケモンの弱点は「×4」としてダメージ計算をする。"
)]
fn the_weakness_becomes_times_four() {
    let texts = Texts {
        user: "このポケモンがいるかぎり、相手のバトルポケモンの弱点は「×4」としてダメージ計算をする。",
        ..NOTHING
    };
    let you = || side().active(FIGHTER);
    // FIGHTER の弱点は炎の ×2。
    let mut plain = scenario(texts, you(), foe()).build();
    plain.use_attack(0);
    assert_eq!(counters(&mut plain, OPPONENT), 10);
    let mut game = scenario(texts, you().bench(USER), foe()).build();
    game.use_attack(0);
    // 200 ダメージできぜつする。
    game.take_prize(0);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [FIGHTER]);
    let mut game = scenario(texts, you().bench(USER), side().active(DANCER)).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 5);
}

/// ベンチにいるときだけ、相手のワザのダメージを受けない。
#[effect_test("このポケモンは、ベンチにいるかぎり、相手のポケモンからワザのダメージを受けない。")]
fn a_benched_fossil_takes_no_damage() {
    let texts = Texts {
        fossil: "このポケモンは、ベンチにいるかぎり、相手のポケモンからワザのダメージを受けない。",
        attack: (
            None,
            "相手のベンチポケモン1匹に、50ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        ),
        ..NOTHING
    };
    let you = side().active(pokemon(FIGHTER).energies([FIRE]).tools([MACHINE]));
    let foe = side().active(FIGHTER).bench(FOSSIL).bench(FIGHTER);
    let mut game = scenario(texts, you, foe).build();
    let choice = tool_attack(&mut game).unwrap();
    game.apply(choice);
    choose(&mut game, FOSSIL);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(0));

    let mut game = scenario(texts, side().active(FIGHTER), side().active(FOSSIL)).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 5);
}

/// サポートの効果だけを受けない。
#[effect_test("このポケモンは、相手が手札からサポートを出して使ったとき、その効果を受けない。")]
fn a_fossil_ignores_the_opponents_supporters() {
    let gust = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    for (kind, moved) in [(TrainerKind::Supporter, false), (TrainerKind::Item, true)] {
        let texts = Texts {
            fossil: "このポケモンは、相手が手札からサポートを出して使ったとき、その効果を受けない。",
            card: (kind, gust),
            ..NOTHING
        };
        let you = side().active(FIGHTER).hand([CARD]);
        let foe = side().active(FIGHTER).bench(FOSSIL);
        let mut game = scenario(texts, you, foe).build();
        let card = game.in_hand(YOU, CARD);
        if game.offers(Choice::Play { card }) {
            game.play(CARD);
            if game.waiting().1 != DecisionKind::MainAction {
                choose(&mut game, FOSSIL);
            }
        }
        assert_main(&mut game, YOU);
        let active = game.id_of(game.active(OPPONENT).card());
        assert_eq!(active == FOSSIL, moved, "{kind:?}");
    }
}

/// 相手のポケモンに特殊エネルギーがついているときだけ、ダメージも効果も受けない。
#[effect_test(
    "このポケモンは、特殊エネルギーがついている相手のポケモンから、ワザのダメージや効果を受けない。"
)]
fn attackers_with_special_energy_do_nothing() {
    let texts = Texts {
        user: "このポケモンは、特殊エネルギーがついている相手のポケモンから、ワザのダメージや効果を受けない。",
        attack: (Some(100), "相手のバトルポケモンをどくにする。"),
        ..NOTHING
    };
    for (energies, taken) in [(vec![FIRE], true), (vec![FIRE, SPECIAL], false)] {
        let you = side().active(pokemon(FIGHTER).energies(energies).tools([MACHINE]));
        let mut game = scenario(texts, you, side().active(USER)).build();
        let choice = tool_attack(&mut game).unwrap();
        game.apply(choice);
        assert_eq!(counters(&mut game, OPPONENT) >= 10, taken);
        let conditions = game.active(OPPONENT).conditions();
        assert_eq!(conditions.has(SpecialCondition::Poisoned), taken);
    }
}

/// ベンチにいるときだけ、自分のポケモン全員を守る。
#[effect_test(
    "このポケモンがベンチにいるかぎり、自分のポケモン全員は、ついているエネルギーが2個以下の相手のポケモンからワザのダメージを受けない。"
)]
fn attackers_with_few_energies_deal_no_damage() {
    let texts = Texts {
        user: "このポケモンがベンチにいるかぎり、自分のポケモン全員は、ついているエネルギーが2個以下の相手のポケモンからワザのダメージを受けない。",
        ..NOTHING
    };
    for (energies, benched, taken) in [(0, true, 0), (2, true, 0), (3, true, 10), (2, false, 10)] {
        let you = side().active(pokemon(FIGHTER).energies(vec![FIRE; energies]));
        let foe = if benched {
            side().active(FIGHTER).bench(USER)
        } else {
            side().active(FIGHTER).bench(DANCER)
        };
        let mut game = scenario(texts, you, foe).build();
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT), taken, "{energies} {benched}");
    }
    // バトル場にいれば働かない。
    let mut game = scenario(texts, side().active(FIGHTER), side().active(USER)).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 5);
}

/// 進化ポケモンだけ。化石は、たねポケモンに数える。
#[effect_test(
    "このポケモンがいるかぎり、自分のポケモンが使うワザの、相手のバトル場の進化ポケモンへのダメージは「+30」される。"
)]
fn evolved_active_pokemon_take_more_damage() {
    let texts = Texts {
        user: "このポケモンがいるかぎり、自分のポケモンが使うワザの、相手のバトル場の進化ポケモンへのダメージは「+30」される。",
        ..NOTHING
    };
    for (foe, taken) in [(STAGE1, 8), (DANCER, 5), (FOSSIL, 5)] {
        let you = side().active(FIGHTER).bench(USER);
        let mut game = scenario(texts, you, side().active(foe)).build();
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT), taken, "{foe:?}");
    }
}

const SLIP: &str = "このポケモンがいるかぎり、相手のバトルポケモンがにげるとき、相手はコインを1回投げる。ウラなら、にげるためのエネルギーはトラッシュせず、入れ替えをしない。この特性の効果は重ならない。";

/// ウラなら、エネルギーは残り、にげる権利を使う。何匹いても、コインは 1 回（公式 Q&A のヌメルゴン）。
#[effect_test(
    "このポケモンがいるかぎり、相手のバトルポケモンがにげるとき、相手はコインを1回投げる。ウラなら、にげるためのエネルギーはトラッシュせず、入れ替えをしない。この特性の効果は重ならない。"
)]
fn retreating_needs_heads() {
    let texts = Texts {
        user: SLIP,
        ..NOTHING
    };
    let game = |face: CoinFace| {
        let you = side()
            .active(pokemon(FIGHTER).energies([FIRE]))
            .bench(STAGE1);
        let foe = side().active(USER).bench(USER);
        scenario(texts, you, foe).coins([face]).build()
    };
    let mut tails = game(Tails);
    tails.apply(Choice::Retreat);
    assert_main(&mut tails, YOU);
    assert_eq!(tails.active(YOU).energies().len(), 1);
    assert_eq!(tails.id_of(tails.active(YOU).card()), FIGHTER);
    assert!(!tails.offers(Choice::Retreat));

    let mut heads = game(Heads);
    heads.apply(Choice::Retreat);
    while heads.waiting().1 != DecisionKind::MainAction {
        let choice = heads.decision().choices().first().copied();
        heads.apply(choice.unwrap());
    }
    assert_eq!(heads.coins_left(), 0);
    assert_eq!(heads.id_of(heads.active(YOU).card()), STAGE1);
    assert_eq!(heads.ids(YOU, Zone::Discard), [FIRE]);
}

/// にげるためのエネルギーがいらなくても投げる（公式 Q&A のヌメルゴン）。
#[test]
fn retreating_for_free_still_needs_heads() {
    let texts = Texts {
        user: SLIP,
        card: (
            TrainerKind::Tool,
            "このカードをつけているポケモンは、にげるためのエネルギーが2個ぶん少なくなる。",
        ),
        ..NOTHING
    };
    let you = side().active(pokemon(FIGHTER).tools([CARD])).bench(STAGE1);
    let mut game = scenario(texts, you, side().active(USER))
        .coins([Tails])
        .build();
    game.apply(Choice::Retreat);
    assert_main(&mut game, YOU);
    assert_eq!(game.coins_left(), 0);
    assert_eq!(game.id_of(game.active(YOU).card()), FIGHTER);
}

/// オモテなら、3 つから 1 つを選ぶ。
#[effect_test(
    "自分の番に1回使える。コインを1回投げオモテなら、どく・やけど・こんらんの中から1つ選び、相手のバトルポケモンをその状態にする。"
)]
fn heads_lets_you_choose_a_condition() {
    let text = "自分の番に1回使える。コインを1回投げオモテなら、どく・やけど・こんらんの中から1つ選び、相手のバトルポケモンをその状態にする。";
    let texts = Texts {
        user: text,
        ..NOTHING
    };
    let chosen = [
        SpecialCondition::Poisoned,
        SpecialCondition::Burned,
        SpecialCondition::Confused,
    ];
    for (index, condition) in (0..).zip(chosen) {
        let you = side().active(USER);
        let mut game = scenario(texts, you, foe()).coins([Heads]).build();
        let user = game.active(YOU).card();
        game.apply(ability_of(user));
        game.choose_option(index);
        assert_main(&mut game, YOU);
        let conditions = game.active(OPPONENT).conditions();
        for other in chosen {
            assert_eq!(conditions.has(other), other == condition, "{other:?}");
        }
    }
    let mut game = scenario(texts, side().active(USER), foe())
        .coins([Tails])
        .build();
    let user = game.active(YOU).card();
    game.apply(ability_of(user));
    assert_main(&mut game, YOU);
    let conditions = game.active(OPPONENT).conditions();
    assert!(!chosen.iter().any(|&condition| conditions.has(condition)));
}

/// 相手のたねポケモンだけで、化石も数える。ベンチにいれば働かない。
#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手のたねポケモンは、ワザを使うためのエネルギーが、無色エネルギー1個ぶん多くなる。"
)]
fn basic_pokemon_pay_one_more_energy() {
    let texts = Texts {
        user: "このポケモンがバトル場にいるかぎり、相手のたねポケモンは、ワザを使うためのエネルギーが、無色エネルギー1個ぶん多くなる。",
        ..NOTHING
    };
    for (attacker, energies, active, usable) in [
        (FIGHTER, 0, USER, false),
        (FIGHTER, 1, USER, true),
        (STAGE1, 0, USER, true),
        (FIGHTER, 0, DANCER, true),
    ] {
        let you = side().active(pokemon(attacker).energies(vec![FIRE; energies]));
        let foe = side().active(active).bench(USER);
        let mut game = scenario(texts, you, foe).build();
        let attack = Choice::Attack {
            attack: AttackIndex(0),
        };
        assert_eq!(game.offers(attack), usable, "{attacker:?} {active:?}");
    }
    for (energies, usable) in [(1, false), (2, true)] {
        let fossil = pokemon(FOSSIL)
            .energies(vec![FIRE; energies])
            .tools([MACHINE]);
        let you = side().active(fossil);
        let mut game = scenario(texts, you, side().active(USER)).build();
        assert_eq!(tool_attack(&mut game).is_some(), usable, "{energies}");
    }
}

/// にげるためのエネルギーを持たず、増やす効果も受けない（公式 Q&A の「めずらしい化石」と「ガラル鉱山」）。
#[test]
fn a_fossil_has_no_retreat_cost() {
    for (active, cost) in [(FOSSIL, None), (FIGHTER, Some(RetreatCost(2)))] {
        let mut game = scenario(NOTHING, side().active(active), foe()).build();
        game.decision();
        game.resolve(ptcg_engine::Effect::ApplyContinuous {
            target: ptcg_engine::Target::Active(ptcg_engine::PlayerSpec::You),
            effect: ptcg_engine::ContinuousEffect::RetreatCost(1),
            duration: ptcg_engine::Duration::ThisTurn,
        });
        game.decision();
        let seen = game.state().observe(YOU);
        let stats = seen.player(YOU).active().unwrap().stats().unwrap();
        assert_eq!(stats.retreat_cost(), cost, "{active:?}");
    }
}

// --- ワザが書かれている「ポケモンのどうぐ」 ---

/// エネルギーが足りるときだけ使え、つけた番の終わりにトラッシュする。
#[effect_test(
    "このカードをつけているポケモンは、このカードに書かれているワザを使える。［ワザを使うためのエネルギーは必要。］ポケモンについているこのカードは、自分の番の終わりにトラッシュする。"
)]
fn a_machine_lends_its_attack_until_the_end_of_the_turn() {
    let holder = |energies: usize| {
        pokemon(FIGHTER)
            .energies(vec![FIRE; energies])
            .tools([MACHINE])
    };
    let mut game = scenario(NOTHING, side().active(holder(0)), foe()).build();
    assert_eq!(tool_attack(&mut game), None);
    game.end_turn();
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.ids(YOU, Zone::Discard), [MACHINE]);

    let mut game = scenario(NOTHING, side().active(holder(1)), side().active(USER)).build();
    let choice = tool_attack(&mut game).unwrap();
    game.apply(choice);
    assert_eq!(counters(&mut game, OPPONENT), 10);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.ids(YOU, Zone::Discard), [MACHINE]);
}

/// ベンチのポケモンについていても、自分の番の終わりにトラッシュする。相手の番の終わりにはしない。
#[test]
fn a_machine_on_the_bench_is_discarded_only_on_its_owners_turn() {
    let you = side()
        .active(FIGHTER)
        .bench(pokemon(FIGHTER).tools([MACHINE]));
    let foe = side().active(pokemon(FIGHTER).tools([MACHINE]));
    let mut game = scenario(NOTHING, you, foe).build();
    game.end_turn();
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.ids(YOU, Zone::Discard), [MACHINE]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), []);
}

/// どうぐの効果がなくなっていれば、ワザは使えず、トラッシュもしない（公式 Q&A のジャミングタワー）。
#[test]
fn a_negated_machine_does_nothing() {
    let you = side()
        .active(pokemon(FIGHTER).energies([FIRE]).tools([MACHINE]))
        .stadium(JAMMER);
    let mut game = scenario(NOTHING, you, foe()).build();
    assert_eq!(tool_attack(&mut game), None);
    game.end_turn();
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.active(YOU).tools().len(), 1);
}

/// つけているポケモンが持つワザではないので、「持っているワザを2回連続で使える」では続けて使えず、
/// 「持つワザ」を選ぶ効果でも選べない（公式 Q&A）。
#[test]
fn a_lent_attack_is_not_an_attack_the_pokemon_has() {
    let dancer = pokemon(DANCER).energies([FIRE]).tools([MACHINE]);
    let you = side().active(dancer.clone()).stadium(FESTIVAL);
    let mut game = scenario(NOTHING, you, side().active(USER)).build();
    let choice = tool_attack(&mut game).unwrap();
    game.apply(choice);
    assert_main(&mut game, OPPONENT);
    assert_eq!(counters(&mut game, OPPONENT), 10);

    // 持っているワザのあとの 2 回目にも、選べない。
    let you = side().active(dancer.clone()).stadium(FESTIVAL);
    let mut game = scenario(NOTHING, you, side().active(USER)).build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::SecondAttack));
    assert_eq!(tool_attack(&mut game), None);

    let foe = side().active(dancer);
    let mut game = scenario(NOTHING, side().active(COPIER), foe).build();
    game.use_attack(0);
    while game.waiting() != (OPPONENT, DecisionKind::MainAction) {
        let choice = game.decision().choices().first().copied();
        game.apply(choice.unwrap());
    }
    assert_eq!(counters(&mut game, OPPONENT), 5);
}

/// 番の終わりにトラッシュする文が無いものは、つけたままになる。
#[effect_test(
    "このカードをつけているポケモンは、このカードに書かれているワザを使える。［ワザを使うためのエネルギーは必要。］"
)]
fn a_tool_with_an_attack_stays() {
    let texts = Texts {
        machine: KEPT_TEXT,
        ..NOTHING
    };
    let you = side().active(pokemon(FIGHTER).energies([FIRE]).tools([MACHINE]));
    let mut game = scenario(texts, you, foe()).build();
    assert!(tool_attack(&mut game).is_some());
    game.end_turn();
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.active(YOU).tools().len(), 1);
}

/// ほかのポケモンにもつけられるが、ワザは使えない（公式 Q&A のコアメモリ）。
#[effect_test(
    "このカードをつけている「たたかう」は、このカードに書かれているワザを使える。［ワザを使うためのエネルギーは必要。］"
)]
fn only_the_named_pokemon_uses_the_attack() {
    let texts = Texts {
        machine: "このカードをつけている「たたかう」は、このカードに書かれているワザを使える。［ワザを使うためのエネルギーは必要。］",
        ..NOTHING
    };
    for (holder, usable) in [(FIGHTER, true), (USER, false)] {
        let you = side().active(pokemon(holder).energies([FIRE]).tools([MACHINE]));
        let mut game = scenario(texts, you, foe()).build();
        assert_eq!(tool_attack(&mut game).is_some(), usable, "{holder:?}");
    }
    let you = side().active(USER).hand([MACHINE]);
    let mut game = scenario(texts, you, foe()).build();
    let (tool, to) = (game.in_hand(YOU, MACHINE), game.active(YOU).card());
    assert!(game.offers(Choice::AttachTool { tool, to }));
}

// --- どうぐに書かれているワザ ---

fn machine_game(attack: (Option<u16>, &'static str), you: Side, foe: Side) -> Game {
    scenario(Texts { attack, ..NOTHING }, you, foe).build()
}

fn machine_holder() -> ptcg_engine::testing::PokemonSpec {
    pokemon(FIGHTER).energies([FIRE]).tools([MACHINE])
}

/// 出したばかりのポケモンも進化でき、進化させる数は選べる（公式 Q&A のワザマシン エヴォリューション）。
#[effect_test(
    "自分のベンチポケモンを2匹まで選び、そのポケモンから進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。"
)]
fn benched_pokemon_evolve_from_the_deck() {
    let text = "自分のベンチポケモンを2匹まで選び、そのポケモンから進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。";
    let you = Side::new()
        .prizes([FIRE; 6])
        .active(machine_holder())
        .bench(STAGE1)
        .hand([FOSSIL])
        .deck([STAGE2, FIRE, STAGE1]);
    let mut game = machine_game((None, text), you, foe());
    let choice = play_fossil(&game);
    game.apply(choice);
    let choice = tool_attack(&mut game).unwrap();
    game.apply(choice);
    let (first, second) = (game.bench(YOU, 0).card(), game.bench(YOU, 1).card());
    game.choose(first);
    game.choose(second);
    while game.waiting().0 == YOU {
        let choice = game.decision().choices().first().copied();
        game.apply(choice.unwrap());
    }
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), STAGE2);
    assert_eq!(game.id_of(game.bench(YOU, 1).card()), STAGE1);
}

/// ダメカンがのっているポケモンだけを選べる。ベンチには弱点を計算しない。
#[effect_test(
    "ダメカンがのっている相手のポケモン1匹に、100ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn only_damaged_pokemon_are_hit() {
    let text = "ダメカンがのっている相手のポケモン1匹に、100ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let foe = side()
        .active(DANCER)
        .bench(pokemon(FIGHTER).counters(1))
        .bench(pokemon(USER).counters(1));
    let mut game = machine_game((None, text), side().active(machine_holder()), foe);
    let choice = tool_attack(&mut game).unwrap();
    game.apply(choice);
    assert_eq!(offered(&mut game), [FIGHTER, USER]);
    choose(&mut game, FIGHTER);
    assert_main(&mut game, OPPONENT);
    assert_eq!(
        game.bench(OPPONENT, 0).damage_counters(),
        DamageCounters(11)
    );
}

#[effect_test("このワザは、相手のサイドの残り枚数が1枚のときにしか使えない。")]
fn the_last_prize_unlocks_the_attack() {
    let text = "このワザは、相手のサイドの残り枚数が1枚のときにしか使えない。";
    for (prizes, usable) in [(1, true), (2, false)] {
        let foe = Side::new()
            .prizes(vec![FIRE; prizes])
            .deck([FIRE; 9])
            .active(USER);
        let mut game = machine_game((Some(280), text), side().active(machine_holder()), foe);
        assert_eq!(tool_attack(&mut game).is_some(), usable, "{prizes}");
    }
}

/// どうぐがついているポケモンだけに、1 枚ずつつける。
#[effect_test(
    "「トレーナーズ7」がついている自分のポケモン全員に、山札から基本エネルギーを1枚ずつつける。そして山札を切る。"
)]
fn each_holder_of_the_tool_gets_an_energy() {
    let text = "「トレーナーズ7」がついている自分のポケモン全員に、山札から基本エネルギーを1枚ずつつける。そして山札を切る。";
    let texts = Texts {
        machine: KEPT_TEXT,
        attack: (None, text),
        ..NOTHING
    };
    let you = Side::new()
        .prizes([FIRE; 6])
        .active(machine_holder())
        .bench(USER)
        .bench(pokemon(USER).tools([MACHINE]))
        .deck([FIRE, FIGHTING, FIRE, SPECIAL]);
    let mut game = scenario(texts, you, foe()).build();
    let choice = tool_attack(&mut game).unwrap();
    game.apply(choice);
    assert!(!offered(&mut game).contains(&SPECIAL));
    while game.waiting().0 == YOU {
        let choice = game.decision().choices().first().copied();
        game.apply(choice.unwrap());
    }
    assert_eq!(game.active(YOU).energies().len(), 2);
    assert_eq!(game.bench(YOU, 0).energies().len(), 0);
    assert_eq!(game.bench(YOU, 1).energies().len(), 1);
}

/// もともと弱点の無いポケモンの弱点は変わるが、化石の弱点は変わらない（公式 Q&A のポリゴン「テクスチャー4」と
/// 「なぞの化石」）。
#[test]
fn a_fossil_does_not_get_a_weakness() {
    let text = "次の自分の番の終わりまで、このワザを受けたポケモンの弱点は雷タイプになる。［弱点は「×2」でダメージ計算をする。］";
    let texts = Texts {
        fossil: "このポケモンは、相手が手札からサポートを出して使ったとき、その効果を受けない。",
        attack: (None, text),
        ..NOTHING
    };
    for (foe, taken) in [(FOSSIL, 2), (DANCER, 4)] {
        let mut cards = cards(texts);
        let mut lightning = basic(FIGHTER.0, "たたかう", 200);
        lightning.pokemon_type = EnergyType::Lightning;
        lightning.attacks.push(attack(Some((20, None)), ""));
        cards[0] = CardData::Pokemon(lightning);
        let you = side().active(pokemon(FIGHTER).energies([FIRE]).tools([MACHINE]));
        let mut game = Scenario::new(db(cards))
            .turn(3)
            .you(you)
            .opponent(side().active(foe).bench(FIGHTER))
            .build();
        let choice = tool_attack(&mut game).unwrap();
        game.apply(choice);
        assert_main(&mut game, OPPONENT);
        game.end_turn();
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT), taken, "{foe:?}");
    }
}

// --- 退化と、場を離れる効果（#221、#227） ---

const PEEL_ALL: &str = "相手の進化しているポケモン全員の上から、それぞれ「進化カード」を1枚ずつはがして退化させる。はがしたカードは、相手の手札にもどす。";

/// 相手が、ダメカンが `counters` 個のっているベンチの化石を進化させたあとの、自分の番。直接場に出た STAGE1 は、
/// 進化していない。
fn evolved_fossil(attack: (Option<u16>, &'static str), counters: u16) -> Game {
    let texts = Texts {
        machine: KEPT_TEXT,
        attack,
        ..NOTHING
    };
    let foe = side()
        .active(FIGHTER)
        .bench(FOSSIL)
        .bench(STAGE1)
        .hand([STAGE1]);
    let mut game = scenario(texts, side().active(machine_holder()), foe).build();
    game.end_turn();
    let card = game.in_hand(OPPONENT, STAGE1);
    let target = game.bench(OPPONENT, 0).card();
    game.apply(Choice::Evolve { card, target });
    game.end_turn();
    game.decision();
    let evolved = game.bench(OPPONENT, 0).card();
    game.place_damage_counters(evolved, counters);
    game
}

fn use_tool_attack(game: &mut Game) {
    let choice = tool_attack(game).unwrap();
    game.apply(choice);
}

fn has(game: &Game, zone: Zone, id: CardId) -> bool {
    game.ids(OPPONENT, zone).contains(&id)
}

/// 化石まで退化する。残り HP が無くなればきぜつし、化石はトラッシュする。
#[effect_test(
    "相手の進化しているポケモン全員の上から、それぞれ「進化カード」を1枚ずつはがして退化させる。はがしたカードは、相手の手札にもどす。"
)]
fn a_pokemon_devolves_into_its_fossil() {
    let mut game = evolved_fossil((None, PEEL_ALL), 5);
    use_tool_attack(&mut game);
    assert_main(&mut game, OPPONENT);
    let bench = [0, 1].map(|i| game.id_of(game.bench(OPPONENT, i).card()));
    assert_eq!(bench, [FOSSIL, STAGE1]);
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(5));
    assert!(has(&game, Zone::Hand, STAGE1));

    let mut game = evolved_fossil((None, PEEL_ALL), 6);
    use_tool_attack(&mut game);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert!(has(&game, Zone::Hand, STAGE1) && has(&game, Zone::Discard, FOSSIL));
    assert!(!has(&game, Zone::Hand, FOSSIL));
}

#[effect_test(
    "相手の進化しているポケモン全員の上から、それぞれ「進化カード」を1枚ずつはがして退化させる。はがしたカードは、相手の山札にもどして切る。"
)]
fn devolved_cards_can_return_to_the_deck() {
    let text = "相手の進化しているポケモン全員の上から、それぞれ「進化カード」を1枚ずつはがして退化させる。はがしたカードは、相手の山札にもどして切る。";
    let mut game = evolved_fossil((None, text), 0);
    let deck = game.ids(OPPONENT, Zone::Deck).len();
    use_tool_attack(&mut game);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.id_of(game.bench(OPPONENT, 0).card()), FOSSIL);
    // 相手は番のはじめに 1 枚引く。
    let left = game.ids(OPPONENT, Zone::Deck).len() + 1;
    assert_eq!(left, deck + 1);
    assert!(has(&game, Zone::Deck, STAGE1) || has(&game, Zone::Hand, STAGE1));
}

/// 進化しているポケモンだけを選べる。
#[effect_test(
    "相手の進化しているポケモンを1匹選び、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。"
)]
fn a_chosen_pokemon_devolves() {
    let text = "相手の進化しているポケモンを1匹選び、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。";
    let mut game = evolved_fossil((None, text), 0);
    use_tool_attack(&mut game);
    if game.waiting().1 != DecisionKind::MainAction {
        assert_eq!(offered(&mut game), [STAGE1]);
        choose(&mut game, STAGE1);
    }
    assert_main(&mut game, OPPONENT);
    let bench = [0, 1].map(|i| game.id_of(game.bench(OPPONENT, i).card()));
    assert_eq!(bench, [FOSSIL, STAGE1]);
}

/// ダメージは、退化する前のポケモンが受ける。退化できぜつしても、ワザのダメージによるきぜつではない（公式 Q&A の
/// プテラ「たいかこうせん」とヘビーバトン）。
#[effect_test(
    "相手の進化しているバトルポケモンから、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。"
)]
fn the_active_pokemon_devolves_after_the_damage() {
    let text = "相手の進化しているバトルポケモンから、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。";
    let texts = Texts {
        machine: KEPT_TEXT,
        attack: (Some(70), text),
        ..NOTHING
    };
    let foe = side().active(FOSSIL).bench(FIGHTER).hand([STAGE1]);
    let mut game = scenario(texts, side().active(machine_holder()), foe).build();
    game.end_turn();
    let card = game.in_hand(OPPONENT, STAGE1);
    let target = game.active(OPPONENT).card();
    game.apply(Choice::Evolve { card, target });
    game.end_turn();
    use_tool_attack(&mut game);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert!(has(&game, Zone::Hand, STAGE1) && has(&game, Zone::Discard, FOSSIL));

    // 進化していなければ、ダメージだけを受ける。
    let mut game = scenario(
        texts,
        side().active(machine_holder()),
        side().active(STAGE1),
    )
    .build();
    use_tool_attack(&mut game);
    assert_eq!(counters(&mut game, OPPONENT), 7);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), STAGE1);
}

#[effect_test(
    "このポケモンがバトル場にいるなら、自分の番に1回使える。相手の進化しているポケモンを1匹選び、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。"
)]
fn an_active_pokemons_ability_devolves() {
    let texts = Texts {
        user: "このポケモンがバトル場にいるなら、自分の番に1回使える。相手の進化しているポケモンを1匹選び、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。",
        ..NOTHING
    };
    for active in [true, false] {
        let you = if active {
            side().active(USER).bench(FIGHTER)
        } else {
            side().active(FIGHTER).bench(USER)
        };
        let foe = side().active(FIGHTER).bench(FOSSIL).hand([STAGE1]);
        let mut game = scenario(texts, you, foe).build();
        game.end_turn();
        let card = game.in_hand(OPPONENT, STAGE1);
        let target = game.bench(OPPONENT, 0).card();
        game.apply(Choice::Evolve { card, target });
        game.end_turn();
        let user = if active {
            game.active(YOU).card()
        } else {
            game.bench(YOU, 0).card()
        };
        assert_eq!(game.offers(ability_of(user)), active);
        if active {
            game.apply(ability_of(user));
            if game.waiting().1 != DecisionKind::MainAction {
                choose(&mut game, STAGE1);
            }
            assert_main(&mut game, YOU);
            assert_eq!(game.id_of(game.bench(OPPONENT, 0).card()), FOSSIL);
            assert!(!game.offers(ability_of(user)));
        }
    }
}

/// 特性のダメカンはのらず、ワザの効果は受ける。選ぶことはできる（公式 Q&A のコハクのまもり）。
#[effect_test("このポケモンは、相手のポケモンから特性の効果を受けない。")]
fn a_fossil_ignores_the_opponents_abilities() {
    let texts = Texts {
        fossil: "このポケモンは、相手のポケモンから特性の効果を受けない。",
        user: "自分の番に1回使える。相手のポケモン1匹に、ダメカンを2個のせる。その後、このポケモンと、ついているすべてのカードを、トラッシュする。",
        attack: (None, "相手のバトルポケモンに、ダメカンを3個のせる。"),
        ..NOTHING
    };
    let you = side().active(machine_holder()).bench(USER);
    let mut game = scenario(texts, you, side().active(FOSSIL).bench(FIGHTER)).build();
    let user = game.bench(YOU, 0).card();
    game.apply(ability_of(user));
    choose(&mut game, FOSSIL);
    assert_main(&mut game, YOU);
    assert_eq!(counters(&mut game, OPPONENT), 0);
    use_tool_attack(&mut game);
    assert_eq!(counters(&mut game, OPPONENT), 3);
}

/// 化石を選んで手札にもどせる（公式 Q&A のフトゥー博士のシナリオとカビゴンドール）。トラッシュする効果でも、
/// 重なったカードがすべて動く。
#[test]
fn a_fossil_leaves_with_the_cards_on_it() {
    let target = Target::Chosen(Var(0));
    let leaves = [
        (Effect::ReturnToHand { target }, Zone::Hand),
        (
            Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            },
            Zone::Discard,
        ),
    ];
    for (leave, zone) in leaves {
        let mut game = evolved_fossil((None, PEEL_ALL), 1);
        game.resolve(Effect::seq([
            Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Evolved,
                store: Var(0),
            },
            leave,
        ]));
        assert_main(&mut game, YOU);
        assert!(has(&game, zone, FOSSIL) && has(&game, zone, STAGE1));
        assert_eq!(game.state().check_invariants(), Ok(()));
    }
}

/// 場に出た化石は、たねポケモン。
#[test]
fn a_fossil_put_on_the_bench_is_a_basic_pokemon() {
    let texts = Texts {
        card: (
            TrainerKind::Stadium,
            "おたがいのプレイヤーは、それぞれ、自分の番に、たねポケモン（悪ポケモンをのぞく）をベンチに出すたび、そのポケモンにダメカンを2個のせる。",
        ),
        ..NOTHING
    };
    let you = side().active(FIGHTER).stadium(CARD).hand([FOSSIL]);
    let mut game = scenario(texts, you, foe()).build();
    let choice = play_fossil(&game);
    game.apply(choice);
    assert_main(&mut game, YOU);
    assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(2));
}

/// 相手の場の化石と同じ名前のカードは、山札ではポケモンではない（公式 Q&A のカビゴンドールとラブラブボール）。
#[test]
fn a_fossil_is_not_searched_by_the_name_in_play() {
    let texts = Texts {
        card: (
            TrainerKind::Item,
            "自分の山札から、相手の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。",
        ),
        ..NOTHING
    };
    let you = || {
        Side::new()
            .prizes([FIRE; 6])
            .active(DANCER)
            .hand([CARD])
            .deck([FOSSIL, FIGHTER, FIRE])
    };
    let mut only_fossil = scenario(texts, you(), side().active(FOSSIL)).build();
    let card = only_fossil.in_hand(YOU, CARD);
    assert!(!only_fossil.offers(Choice::Play { card }));
    let mut game = scenario(texts, you(), side().active(FOSSIL).bench(FIGHTER)).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [FIGHTER]);
}

/// どうぐに書かれているワザでも、受けたダメージと、使うためのエネルギーを数える。
#[test]
fn a_tool_attack_reads_damage_taken_and_its_cost() {
    for (text, energies, taken) in [
        (
            "前の相手の番に、このポケモンが受けたワザのダメージと同じダメージ追加。",
            1,
            8,
        ),
        (
            "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、130ダメージ追加。",
            2,
            3,
        ),
        (
            "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、130ダメージ追加。",
            3,
            16,
        ),
    ] {
        let mut cards = cards(Texts {
            machine: KEPT_TEXT,
            ..NOTHING
        });
        let Some(CardData::Trainer(machine)) = cards.iter_mut().find(|card| card.id() == MACHINE)
        else {
            panic!("どうぐが無い");
        };
        machine.attacks[0].text = text.to_owned();
        machine.attacks[0].damage = attack(Some((30, Some(DamageMark::Plus))), "").damage;
        let active = pokemon(USER)
            .energies(vec![FIGHTING; energies])
            .tools([MACHINE]);
        let mut game = Scenario::new(db(cards))
            .turn(3)
            .you(side().active(active))
            .opponent(side().active(DANCER))
            .build();
        game.end_turn();
        game.use_attack(0);
        use_tool_attack(&mut game);
        assert_eq!(counters(&mut game, OPPONENT), taken, "{text}");
    }
}

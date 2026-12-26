//! ほかのポケモンのワザを使う、2 回続けて使う、場の出入りで使える効果文が、対戦で働くことのテスト
//! （#215）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, DamageCounters, DamageMark, DecisionKind, SpecialCondition,
    Stage, TrainerKind, Zone,
};

use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, basic, db, energy, trainer};

/// 確かめる効果文のワザか特性を持つポケモン。HP 200。
const HOLDER: CardId = CardId(1);
/// 効果文の無い 30 ダメージのワザ「たたく」を持つたねポケモン。HP 200。
const FIGHTER: CardId = CardId(2);
/// [`FIGHTER`] と同じワザを持つ、ルールを持つポケモン。
const EX: CardId = CardId(3);
/// 効果文の「」に書かれたカード。
const NAMED: CardId = CardId(4);
const FIRE: CardId = CardId(5);
const SWITCH: CardId = CardId(6);

const SWITCH_TEXT: &str = "自分のバトルポケモンをベンチポケモンと入れ替える。";

fn fighter(id: CardId, name: &str) -> Pokemon {
    let mut fighter = basic(id.0, name, 200);
    fighter.attacks.push(attack(Some((30, None)), ""));
    fighter
}

fn holder() -> Pokemon {
    basic(HOLDER.0, "ためすポケモン", 200)
}

fn scenario(holder: Pokemon, named: CardData, you: Side, opponent: Side) -> Scenario {
    let mut ex = fighter(EX, "つよいポケモンex");
    ex.tags = CardTags::new([CardTag::Ex, CardTag::RuleBox]).unwrap();
    let cards = vec![
        CardData::Pokemon(holder),
        CardData::Pokemon(fighter(FIGHTER, "たたかうポケモン")),
        CardData::Pokemon(ex),
        named,
        energy(FIRE.0),
        trainer(SWITCH.0, TrainerKind::Item, SWITCH_TEXT),
    ];
    Scenario::new(db(cards))
        .turn(3)
        .you(you.prizes([FIRE; 3]))
        .opponent(opponent.prizes([FIRE; 3]))
}

fn plain() -> CardData {
    CardData::Pokemon(fighter(NAMED, "ほかのポケモン"))
}

fn with_attack(text: &str) -> Pokemon {
    let mut holder = holder();
    holder.attacks = vec![attack(None, text)];
    holder
}

fn with_ability(text: &str) -> Pokemon {
    let mut holder = holder();
    holder.abilities.push(ability(text));
    holder.attacks.push(attack(Some((10, None)), ""));
    holder
}

/// `id` のカードの最初のワザを選ぶ。
fn pick(game: &mut Game, id: CardId) {
    let choices = game.decision().choices().to_vec();
    let choice = choices
        .into_iter()
        .find(|&choice| matches!(choice, Choice::AttackOf { card, .. } if game.id_of(card) == id));
    game.apply(choice.unwrap_or_else(|| panic!("{id:?} のワザを選べない")));
}

const OVER: (ptcg_engine::PlayerId, DecisionKind) = (OPPONENT, DecisionKind::MainAction);

/// 公式 Q&A のマネネ「マネマネごっこ」。
#[effect_test(
    "相手は相手自身の場のポケモンが持っているワザを1つ選ぶ。選ばれたワザをこのワザとして使う。"
)]
fn the_opponent_picks_one_of_their_attacks() {
    let text =
        "相手は相手自身の場のポケモンが持っているワザを1つ選ぶ。選ばれたワザをこのワザとして使う。";
    let opponent = Side::new().active(NAMED).bench(FIGHTER).deck([FIRE; 3]);
    let you = Side::new().active(HOLDER);
    let mut game = scenario(with_attack(text), plain(), you, opponent).build();
    game.use_attack(0);
    assert_eq!(game.waiting().0, OPPONENT);
    pick(&mut game, FIGHTER);
    assert_eq!(game.waiting(), OVER);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
}

/// 公式 Q&A のロケット団のペルシアンex「こうまんしれい」。10 枚に足りなければ、あるぶんだけ。
#[effect_test(
    "相手の山札を上から10枚オモテにする。のぞむなら、その中にあるポケモンが持つワザを1つ選び、このワザとして使う。オモテにしたカードは山札にもどして切る。"
)]
fn an_attack_comes_from_the_opponents_deck() {
    let text = "相手の山札を上から10枚オモテにする。のぞむなら、その中にあるポケモンが持つワザを1つ選び、このワザとして使う。オモテにしたカードは山札にもどして切る。";
    for (picks, counters) in [(true, 3), (false, 0)] {
        let opponent = Side::new().active(HOLDER).deck([FIRE, FIGHTER, FIRE]);
        let you = Side::new().active(HOLDER);
        let mut game = scenario(with_attack(text), plain(), you, opponent).build();
        game.use_attack(0);
        if picks {
            pick(&mut game, FIGHTER);
        } else {
            game.done();
        }
        assert_eq!(game.waiting(), OVER);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

/// 公式 Q&A のヤドキング「ひらめきチャレンジ」。「ルールを持つポケモン」のワザは使えない。
#[effect_test(
    "自分の山札を上から1枚トラッシュし、そのカードがポケモン（「ルールを持つポケモン」をのぞく）なら、そのポケモンが持っているワザを1つ選び、このワザとして使う。"
)]
fn an_attack_comes_from_the_discarded_card() {
    let text = "自分の山札を上から1枚トラッシュし、そのカードがポケモン（「ルールを持つポケモン」をのぞく）なら、そのポケモンが持っているワザを1つ選び、このワザとして使う。";
    for (top, counters) in [(FIGHTER, 3), (EX, 0), (FIRE, 0)] {
        let you = Side::new().active(HOLDER).deck([top, FIRE]);
        let opponent = Side::new().active(HOLDER).deck([FIRE; 3]);
        let mut game = scenario(with_attack(text), plain(), you, opponent).build();
        game.use_attack(0);
        if counters > 0 {
            pick(&mut game, FIGHTER);
        }
        assert_eq!(game.waiting(), OVER, "{top:?}");
        assert_eq!(game.ids(YOU, Zone::Discard), [top]);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

/// 公式 Q&A のイルカマン「マイティチェンジ」。
#[effect_test(
    "自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。自分の山札から「イルカマンex」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。そして山札を切る。"
)]
fn the_card_is_replaced_from_the_deck() {
    let text = "自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。自分の山札から「イルカマンex」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。そして山札を切る。";
    let named = CardData::Pokemon(fighter(NAMED, "イルカマンex"));
    let you = Side::new()
        .active(pokemon(HOLDER).counters(2).energies([FIRE]))
        .bench(FIGHTER)
        .hand([SWITCH])
        .deck([NAMED, FIRE]);
    let opponent = Side::new().active(FIGHTER).deck([FIRE; 3]);
    let mut game = scenario(with_ability(text), named, you, opponent).build();
    game.play(SWITCH);
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    game.decision();
    let choice = Choice::UseAbility {
        pokemon: game.bench(YOU, 0).card(),
        ability: ptcg_engine::AbilityIndex(0),
    };
    game.apply(choice);
    let [Choice::Card(card), Choice::Done] = *game.decision().choices() else {
        panic!("山札の 1 枚を選べない");
    };
    game.choose(card);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    let replaced = game.bench(YOU, 0);
    assert_eq!(game.id_of(replaced.card()), NAMED);
    assert_eq!(replaced.damage_counters(), DamageCounters(2));
    assert_eq!(replaced.energies().len(), 1);
    let mut deck = game.ids(YOU, Zone::Deck);
    deck.sort();
    assert_eq!(deck, [HOLDER, FIRE]);
}

/// 手札からは進化させられない（公式 Q&A のイルカマンex「マイティソウル」）。
#[effect_test(
    "このカードは、「イルカマン」の特性「マイティチェンジ」の効果によってしか場に出せない。"
)]
fn the_card_cannot_be_played_by_evolving() {
    let text =
        "このカードは、「イルカマン」の特性「マイティチェンジ」の効果によってしか場に出せない。";
    for (blocked, holder) in [(true, with_ability(text)), (false, holder())] {
        let mut holder = holder;
        holder.stage = Stage::Stage1;
        holder.evolves_from = Some("たたかうポケモン".to_owned());
        let named = CardData::Pokemon(fighter(NAMED, "イルカマン"));
        let you = Side::new().active(FIGHTER).hand([HOLDER]).deck([FIRE]);
        let opponent = Side::new().active(FIGHTER).deck([FIRE; 3]);
        let mut game = scenario(holder, named, you, opponent).build();
        let evolve = Choice::Evolve {
            card: game.in_hand(YOU, HOLDER),
            target: game.active(YOU).card(),
        };
        assert_eq!(game.offers(evolve), !blocked);
    }
}

/// スタジアムが出ているときだけ、2 回続けて使える（公式 Q&A のカミッチュ「おまつりおんど」）。
#[effect_test(
    "場に「お祭り会場」が出ているなら、このポケモンは、持っているワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）"
)]
fn an_attack_is_used_twice_at_the_festival() {
    let text = "場に「お祭り会場」が出ているなら、このポケモンは、持っているワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）";
    for festival in [true, false] {
        let stadium = trainer(
            NAMED.0,
            TrainerKind::Stadium,
            "エネルギーがついているおたがいのポケモン全員は、特殊状態にならず、受けている特殊状態は、すべて回復する。",
        );
        let stadium = match stadium {
            CardData::Trainer(mut stadium) => {
                "お祭り会場".clone_into(&mut stadium.name);
                CardData::Trainer(stadium)
            }
            other @ (CardData::Pokemon(_)
            | CardData::BasicEnergy(_)
            | CardData::SpecialEnergy(_)) => other,
        };
        let you = Side::new().active(HOLDER);
        let you = if festival { you.stadium(NAMED) } else { you };
        let opponent = Side::new().active(FIGHTER).deck([FIRE; 3]);
        let mut game = scenario(with_ability(text), stadium, you, opponent).build();
        game.use_attack(0);
        if festival {
            assert_eq!(game.waiting(), (YOU, DecisionKind::SecondAttack));
            game.use_attack(0);
        }
        assert_eq!(game.waiting(), OVER);
        let hits = if festival { 2 } else { 1 };
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(hits));
    }
}

/// エネルギーがついているポケモンだけが、特殊状態から回復する。
#[effect_test(
    "エネルギーがついているおたがいのポケモン全員は、特殊状態にならず、受けている特殊状態は、すべて回復する。"
)]
fn the_festival_recovers_conditions() {
    let text = "エネルギーがついているおたがいのポケモン全員は、特殊状態にならず、受けている特殊状態は、すべて回復する。";
    let stadium = trainer(NAMED.0, TrainerKind::Stadium, text);
    let ill = || pokemon(FIGHTER).condition(SpecialCondition::Poisoned);
    let you = Side::new().active(ill()).hand([NAMED]);
    let opponent = Side::new().active(ill().energies([FIRE])).deck([FIRE; 3]);
    let mut game = scenario(holder(), stadium, you, opponent).build();
    game.play(NAMED);
    game.decision();
    assert!(game.active(OPPONENT).conditions().is_empty());
    assert!(!game.active(YOU).conditions().is_empty());
}

/// このポケモンについているエネルギーは選べず、つけ替えるエネルギーが無ければ使えない（上級ガイド
/// p.40〜41）。
#[effect_test(
    "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。自分の場のポケモンについている炎エネルギーを好きなだけ選び、このポケモンにつけ替える。"
)]
fn energies_gather_on_the_pokemon_that_entered() {
    let text = "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。自分の場のポケモンについている炎エネルギーを好きなだけ選び、このポケモンにつけ替える。";
    for (energies, usable) in [(vec![FIRE, FIRE], true), (vec![], false)] {
        let you = Side::new()
            .active(pokemon(FIGHTER).energies(energies))
            .bench(pokemon(HOLDER).energies([FIRE]))
            .hand([SWITCH]);
        let opponent = Side::new().active(FIGHTER).deck([FIRE; 3]);
        let mut game = scenario(with_ability(text), plain(), you, opponent).build();
        game.play(SWITCH);
        let benched = game.bench(YOU, 0).card();
        game.choose(benched);
        game.decision();
        let choice = Choice::UseAbility {
            pokemon: game.active(YOU).card(),
            ability: ptcg_engine::AbilityIndex(0),
        };
        assert_eq!(game.offers(choice), usable);
        if usable {
            game.apply(choice);
            let decision = game.decision();
            assert_eq!((decision.picks().min(), decision.picks().max()), (1, 2));
            game.apply(decision.choices()[0]);
            game.done();
            game.decision();
            assert_eq!(game.active(YOU).energies().len(), 2);
            assert_eq!(game.bench(YOU, 0).energies().len(), 1);
        }
    }
}

/// 手札が 1 枚でもあれば、ダメージを追加しない。
#[effect_test("自分の手札が1枚もないなら、160ダメージ追加。")]
fn an_empty_hand_adds_damage() {
    for (hand, counters) in [(vec![], 17), (vec![FIRE], 1)] {
        let mut holder = holder();
        let printed = Some((10, Some(DamageMark::Plus)));
        let text = "自分の手札が1枚もないなら、160ダメージ追加。";
        holder.attacks = vec![attack(printed, text)];
        let you = Side::new().active(HOLDER).hand(hand);
        let opponent = Side::new().active(FIGHTER).deck([FIRE; 3]);
        let mut game = scenario(holder, plain(), you, opponent).build();
        game.use_attack(0);
        assert_eq!(game.waiting(), OVER);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

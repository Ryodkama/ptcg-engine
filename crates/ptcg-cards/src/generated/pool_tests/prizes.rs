//! サイドを置き直す、足す、トラッシュする、オモテにするカード（#344）。

use ptcg_engine::testing::{Checked, check_information_set};
use ptcg_engine::{Effect, GameRng, PlayerSpec, Var};

use super::sun_moon::{NOTE, can_play, enter, finish_taken, gifted, me, trainer_scene};
use super::*;

/// `text` の GX ワザを使う場面。サイドは `you` と `on` に書く。
fn gx_attack(text: &str, you: Side, on: Side) -> Game {
    attack_game(None, &format!("{text}{NOTE}"), you, on)
}

fn attack_game(damage: Option<(u16, Option<DamageMark>)>, text: &str, you: Side, on: Side) -> Game {
    let scene = scenario(with_text(damage, text), no_card(), Side::new(), plain());
    scene.you(you).opponent(on).build()
}

/// `count` 枚の [`FIRE`] のサイド。
fn on_prizes(count: usize) -> Side {
    plain().prizes(vec![FIRE; count])
}

fn prizes(game: &Game, player: PlayerId) -> Vec<CardId> {
    game.ids(player, Zone::Prizes)
}

/// `viewer` が中身を知っている、`owner` のサイド。
fn known(game: &Game, viewer: PlayerId, owner: PlayerId) -> Vec<CardId> {
    let seen = game.state().observe(viewer);
    let known = seen.player(owner).prizes().known().iter();
    sorted(known.map(|card| card.id()).collect())
}

/// オモテになっている、`owner` のサイドの位置。どちらのプレイヤーにも同じに見える。
fn face_up(game: &Game, owner: PlayerId) -> Vec<u32> {
    let [one, other] = [YOU, OPPONENT].map(|viewer| {
        let seen = game.state().observe(viewer);
        seen.player(owner).prizes().face_up().to_vec()
    });
    assert_eq!(one, other);
    one
}

/// 自分のサイドをすべてオモテにする。
fn turn_up(game: &mut Game) {
    let (player, store) = (PlayerSpec::You, Var(0));
    let turn_up = Effect::ShowPrize {
        prize: store,
        face_up: true,
    };
    game.resolve(Effect::seq([
        Effect::CollectPrizes { player, store },
        turn_up,
    ]));
    game.decision();
}

/// どちらのプレイヤーから見ても、見えないカードを入れ替えて、見えるものが変わらない。
fn assert_hides(game: &Game) {
    assert_eq!(game.state().check_invariants(), Ok(()));
    for viewer in [YOU, OPPONENT] {
        let cards = game.state().cards().iter();
        let theirs = cards.filter(|card| card.owner() != viewer);
        let deck: Vec<CardId> = theirs.map(|card| card.id()).collect();
        let mut rng = GameRng::from_seed([3; 32]);
        let checked = check_information_set(game.state(), viewer, &deck, &mut rng);
        assert_eq!(checked, Checked::Ok);
    }
}

#[effect_test(
    "おたがいのプレイヤーは、それぞれサイドをすべて山札にもどして切る。その後、それぞれ山札を上から3枚、サイドとして置く。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn both_players_play_for_three_prizes() {
    let text = "おたがいのプレイヤーは、それぞれサイドをすべて山札にもどして切る。その後、それぞれ山札を上から3枚、サイドとして置く。";
    let you = me().prizes([FIRE; 5]).deck([LEAF; 4]);
    // 少ないプレイヤーのサイドは増える。
    let on = on_prizes(1).deck([GRASS; 6]);
    let mut game = gx_attack(text, you, on);
    turn_up(&mut game);
    assert_eq!(face_up(&game, YOU), [0, 1, 2, 3, 4]);
    hit(&mut game);
    assert_eq!([YOU, OPPONENT].map(|p| prizes(&game, p).len()), [3, 3]);
    assert_eq!(deck_size(&game, YOU), 6);
    // オモテだったカードも、ウラにもどる。
    assert!(face_up(&game, YOU).is_empty());
    assert!(known(&game, OPPONENT, YOU).is_empty());
    assert_hides(&game);
}

/// 相手は手札を見られているので、置いたカードはどちらも知っている。ウラなので、オモテのサイドには数えない。
#[effect_test(
    "相手の手札を見て、その中にあるカードを1枚、ウラにして相手のサイドとして置く。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_card_in_the_opponents_hand_becomes_a_prize() {
    let text = "相手の手札を見て、その中にあるカードを1枚、ウラにして相手のサイドとして置く。";
    let on = || on_prizes(6).deck([FIRE; 6]);
    let mut game = gx_attack(text, me().prizes([FIRE; 6]), on().hand([LEAF, ITEM]));
    game.use_attack(0);
    must_pick(&mut game, ITEM);
    game.decision();
    assert_eq!(
        prizes(&game, OPPONENT),
        [FIRE, FIRE, FIRE, FIRE, FIRE, FIRE, ITEM]
    );
    assert_eq!(known(&game, YOU, OPPONENT), [ITEM]);
    assert_eq!(known(&game, OPPONENT, OPPONENT), [ITEM]);
    assert!(face_up(&game, OPPONENT).is_empty());
    assert_hides(&game);
    // 手札が無ければ、何も置かない。
    let mut game = gx_attack(text, me().prizes([FIRE; 6]), on());
    hit(&mut game);
    assert_eq!(prizes(&game, OPPONENT).len(), 6);
}

#[effect_test(
    "相手の山札を上から2枚、相手のサイドとして置く。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn the_top_of_the_opponents_deck_becomes_prizes() {
    let text = "相手の山札を上から2枚、相手のサイドとして置く。";
    let on = |deck: &[CardId]| on_prizes(6).deck(deck.iter().copied());
    let you = || me().prizes([FIRE; 6]);
    let mut game = gx_attack(text, you(), on(&[LEAF, ITEM, GRASS, GRASS]));
    hit(&mut game);
    let added = [FIRE, FIRE, FIRE, FIRE, FIRE, FIRE, LEAF, ITEM];
    assert_eq!(prizes(&game, OPPONENT), added);
    for viewer in [YOU, OPPONENT] {
        assert!(known(&game, viewer, OPPONENT).is_empty());
    }
    assert_hides(&game);
    // 1 枚しか無ければ、その 1 枚を置く。
    let mut game = gx_attack(text, you(), on(&[LEAF]));
    game.use_attack(0);
    game.step();
    assert_eq!(prizes(&game, OPPONENT).len(), 7);
}

/// トラッシュのカードは公開なので、置いたカードはどちらも知っている。
#[effect_test(
    "相手のトラッシュにある好きなカードを1枚、相手に見せてから、ウラにして相手のサイドとして置く。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_card_in_the_opponents_discard_pile_becomes_a_prize() {
    let text = "相手のトラッシュにある好きなカードを1枚、相手に見せてから、ウラにして相手のサイドとして置く。";
    let on = on_prizes(6).deck([FIRE; 3]).discard([LEAF, ITEM]);
    let mut game = gx_attack(text, me().prizes([FIRE; 6]), on);
    game.use_attack(0);
    must_pick(&mut game, LEAF);
    game.decision();
    assert_eq!(prizes(&game, OPPONENT)[6], LEAF);
    assert_eq!(discard(&game, OPPONENT), [ITEM]);
    assert_eq!(known(&game, YOU, OPPONENT), [LEAF]);
    assert_eq!(known(&game, OPPONENT, OPPONENT), [LEAF]);
    assert_hides(&game);
}

#[effect_test(
    "自分のサイドを1枚トラッシュし、そのカードがエネルギーなら、自分のポケモンにつける。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_discarded_prize_is_attached_if_it_is_an_energy() {
    let text =
        "自分のサイドを1枚トラッシュし、そのカードがエネルギーなら、自分のポケモンにつける。";
    let on = || on_prizes(6).deck([FIRE; 3]);
    let you = |prizes: &[CardId]| me().bench(LEAF).prizes(prizes.iter().copied());
    let mut game = gx_attack(text, you(&[FIRE, ITEM]), on());
    game.use_attack(0);
    game.take_prize(0);
    must_pick(&mut game, LEAF);
    game.decision();
    assert_eq!(attached(&game, YOU), [0, 1]);
    assert_eq!(prizes(&game, YOU), [ITEM]);
    let mut game = gx_attack(text, you(&[FIRE, ITEM]), on());
    game.use_attack(0);
    game.take_prize(1);
    game.decision();
    assert_eq!(discard(&game, YOU), [ITEM]);
    // 「プリズムスター」のエネルギーは、ロストゾーンに行くが、つけられる（公式 Q&A のビーストエネルギー◇）。
    let prism = CardData::SpecialEnergy(SpecialEnergy {
        id: FIRST,
        name: "たいせつなエネルギー".to_owned(),
        expansion: "SM6".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::new([CardTag::PrismStar]).unwrap(),
        text: NOT_TESTED.to_owned(),
    });
    let user = with_text(None, &format!("{text}{NOTE}"));
    let scene = place(vec![prism], user, no_card(), Side::new(), on());
    let mut game = scene.you(you(&[FIRST, ITEM])).build();
    game.use_attack(0);
    game.take_prize(0);
    must_pick(&mut game, HOLDER);
    game.decision();
    assert_eq!(attached(&game, YOU), [1, 0]);
    // サイドが無くなれば勝つ。
    let mut game = gx_attack(text, you(&[ITEM]), on());
    game.use_attack(0);
    game.take_prize(0);
    assert_eq!(game.outcome(), Outcome::Win(YOU));
}

#[effect_test(
    "自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn all_the_prizes_are_turned_up() {
    let text = "自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）";
    let on = || on_prizes(6).deck([FIRE; 3]);
    let mut game = gx_attack(text, me().prizes([LEAF, ITEM]).deck([FIRE; 3]), on());
    hit(&mut game);
    assert_eq!(face_up(&game, YOU), [0, 1]);
    assert!(face_up(&game, OPPONENT).is_empty());
    for viewer in [YOU, OPPONENT] {
        assert_eq!(known(&game, viewer, YOU), [LEAF, ITEM]);
        assert!(known(&game, viewer, OPPONENT).is_empty());
    }
    assert_hides(&game);
}

#[effect_test(
    "自分のサイドをすべてオモテにする（対戦が終わるまで、そのサイドはオモテのまま）。追加で超エネルギーと悪エネルギーが1個ずつついているなら、自分のサイドを2枚とる。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn extra_energies_take_two_prizes() {
    let text = "自分のサイドをすべてオモテにする（対戦が終わるまで、そのサイドはオモテのまま）。追加で超エネルギーと悪エネルギーが1個ずつついているなら、自分のサイドを2枚とる。";
    for (energies, left) in [(&[PSYCHIC, DARK][..], 2), (&[PSYCHIC, PSYCHIC], 4)] {
        let active = pokemon(HOLDER).energies(energies.iter().copied());
        let you = Side::new().active(active).deck([FIRE; 3]);
        let you = you.prizes([LEAF, ITEM, FIRE, GRASS]);
        let mut game = gx_attack(text, you, on_prizes(6).deck([FIRE; 3]));
        game.use_attack(0);
        finish_taken(&mut game);
        assert_eq!(prizes(&game, YOU).len(), left);
        assert_eq!(face_up(&game, YOU).len(), left);
        assert_hides(&game);
    }
}

#[effect_test(
    "ウラになっている自分のサイドを1枚、オモテにする。そのカードが炎エネルギーなら、50ダメージ追加。（対戦が終わるまで、そのサイドはオモテのまま。）"
)]
fn a_fire_energy_among_the_prizes_adds_damage() {
    const TEXT: &str = "ウラになっている自分のサイドを1枚、オモテにする。そのカードが炎エネルギーなら、50ダメージ追加。（対戦が終わるまで、そのサイドはオモテのまま。）";
    let scene = || {
        let you = me().prizes([LEAF, FIRE]).deck([FIRE; 5]);
        attack_game(Some((50, PLUS)), TEXT, you, on_prizes(6).deck([FIRE; 5]))
    };
    for (slot, id, dealt) in [(0, LEAF, 5), (1, FIRE, 10)] {
        let mut game = scene();
        game.use_attack(0);
        let chosen = game.state().zones(YOU).prizes()[usize::from(slot)];
        game.take_prize(slot);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), dealt);
        assert_eq!(face_up(&game, YOU), [u32::from(slot)]);
        assert_eq!(game.id_of(chosen), id);
        assert_eq!(known(&game, OPPONENT, YOU), [id]);
        assert_hides(&game);
    }
    // ウラのサイドが無くても、もとのダメージは与える。
    let mut game = scene();
    turn_up(&mut game);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 5);
}

#[effect_test(
    "自分のサイドを数えたあと、すべて手札に加える。その後、山札の上から、加えた枚数ぶんのカードを、サイドとして置く。数えた枚数ぶんのサイドを置けないなら、このワザは失敗。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn the_prizes_go_to_the_hand_and_are_replaced() {
    let text = "自分のサイドを数えたあと、すべて手札に加える。その後、山札の上から、加えた枚数ぶんのカードを、サイドとして置く。数えた枚数ぶんのサイドを置けないなら、このワザは失敗。";
    let scene = |deck: &[CardId]| {
        let you = me().prizes([LEAF, ITEM]).deck(deck.iter().copied());
        gx_attack(text, you, on_prizes(6).deck([FIRE; 3]))
    };
    let mut game = scene(&[GRASS, FIRE, SPARK]);
    hit(&mut game);
    assert_eq!(hand(&game, YOU), [LEAF, ITEM]);
    assert_eq!(prizes(&game, YOU), [GRASS, FIRE]);
    assert!(known(&game, YOU, YOU).is_empty());
    assert_hides(&game);
    // 山札が足りなければ、サイドは手札に加わらない。
    let mut game = scene(&[GRASS]);
    hit(&mut game);
    assert!(hand(&game, YOU).is_empty());
    assert_eq!(prizes(&game, YOU), [LEAF, ITEM]);
}

#[effect_test(
    "自分の番に、このカードを手札からベンチに出したとき、1回使える。ウラになっている自分のサイドを1枚、自分の山札の一番上のカードと入れ替える。"
)]
fn a_prize_is_swapped_with_the_top_of_the_deck() {
    const TEXT: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使える。ウラになっている自分のサイドを1枚、自分の山札の一番上のカードと入れ替える。";
    let you = || plain().hand([HOLDER]).deck([GRASS, SPARK]);
    let mut game = gifted(TEXT, you(), plain());
    enter(&mut game);
    game.take_prize(2);
    main_phase(&mut game);
    assert_eq!(prizes(&game, YOU)[2], GRASS);
    assert_eq!(game.ids(YOU, Zone::Deck), [FIRE, SPARK]);
    // 入れ替えたカードは、どちらも見ない。
    assert!(known(&game, YOU, YOU).is_empty());
    assert_hides(&game);
    // 山札が無ければ使えない。
    let mut game = gifted(TEXT, plain().hand([HOLDER]), plain());
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    assert_eq!(ability_offered(&mut game), None);
}

#[effect_test(
    "自分のサイドを数えたあと、すべて山札にもどして切る。その後、山札の上から、もどした枚数ぶんのカードを、サイドとして置く。"
)]
fn the_prizes_are_shuffled_into_the_deck_and_replaced() {
    const TEXT: &str = "自分のサイドを数えたあと、すべて山札にもどして切る。その後、山札の上から、もどした枚数ぶんのカードを、サイドとして置く。";
    let scene = trainer_scene(TrainerKind::Item, TEXT, plain(), plain());
    let you = plain().hand([CARD]).prizes([LEAF; 4]);
    let mut game = scene.you(you).build();
    turn_up(&mut game);
    // 山札が無くても使える。
    assert!(can_play(&mut game));
    play(&mut game);
    main_phase(&mut game);
    assert_eq!((prizes(&game, YOU).len(), deck_size(&game, YOU)), (4, 0));
    assert!(face_up(&game, YOU).is_empty());
    assert_hides(&game);
}

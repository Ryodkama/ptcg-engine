//! 剣盾期のカードで足した句の型（#194）。

use super::*;

const NONE: Option<(u16, Option<DamageMark>)> = None;

fn plus(base: u16) -> Option<(u16, Option<DamageMark>)> {
    Some((base, PLUS))
}

fn times(base: u16) -> Option<(u16, Option<DamageMark>)> {
    Some((base, TIMES))
}

fn with_tag(id: CardId, tags: &[CardTag]) -> CardData {
    let pokemon = named(id, "くべつのあるポケモン", 300);
    CardData::Pokemon(tagged(pokemon, tags.iter().copied()))
}

/// 「ポケモンV」。
fn v(id: CardId) -> CardData {
    with_tag(id, &[CardTag::V, CardTag::RuleBox])
}

fn typed(id: CardId, name: &str, energy_type: EnergyType) -> CardData {
    let mut pokemon = named(id, name, 300);
    pokemon.pokemon_type = energy_type;
    CardData::Pokemon(pokemon)
}

/// ワザを使ったあとの場面。
struct Attack {
    more: Vec<CardData>,
    active: PokemonSpec,
    coins: Vec<CoinFace>,
}

impl Attack {
    fn new() -> Self {
        Self {
            more: Vec::new(),
            active: HOLDER.into(),
            coins: Vec::new(),
        }
    }

    fn cards(more: Vec<CardData>) -> Self {
        Self {
            more,
            ..Self::new()
        }
    }

    fn by(active: PokemonSpec) -> Self {
        Self {
            active,
            ..Self::new()
        }
    }

    fn coins(self, coins: &[CoinFace]) -> Self {
        Self {
            coins: coins.to_vec(),
            ..self
        }
    }

    fn game(
        self,
        damage: Option<(u16, Option<DamageMark>)>,
        text: &str,
        you: Side,
        opponent: Side,
        picks: &[CardId],
    ) -> Game {
        let you = you.active(self.active);
        let scenario = place(self.more, with_text(damage, text), no_card(), you, opponent);
        let mut game = scenario.coins(self.coins).build();
        game.use_attack(0);
        answer(&mut game, picks);
        game
    }

    /// 相手のバトルポケモンにのったダメカン。
    fn hits(
        self,
        damage: Option<(u16, Option<DamageMark>)>,
        text: &str,
        you: Side,
        opponent: Side,
    ) -> u16 {
        counters(&self.game(damage, text, you, opponent, &[]), OPPONENT)
    }
}

/// `text` のグッズを使ったあとの場面。
fn item_with(more: Vec<CardData>, text: &str, you: Side, opponent: Side, picks: &[CardId]) -> Game {
    let card = trainer(CARD.0, TrainerKind::Item, text);
    let mut game = place(more, holder(), card, you.hand([CARD]), opponent).build();
    game.play(CARD);
    answer(&mut game, picks);
    game
}

fn item(text: &str, you: Side, opponent: Side, picks: &[CardId]) -> Game {
    item_with(Vec::new(), text, you, opponent, picks)
}

/// コインを投げるグッズを使ったあとの場面。
fn flipped(coins: &[CoinFace], text: &str, you: Side, picks: &[CardId]) -> Game {
    let card = trainer(CARD.0, TrainerKind::Item, text);
    let scenario = scenario(holder(), card, you.active(PLAIN).hand([CARD]), plain());
    let mut game = scenario.coins(coins.iter().copied()).build();
    game.play(CARD);
    answer(&mut game, picks);
    game
}

/// バトル場の [`HOLDER`] の特性を使ったあとの場面。
fn ability_with(
    more: Vec<CardData>,
    text: &str,
    active: PokemonSpec,
    [you, opponent]: [Side; 2],
    picks: &[CardId],
) -> Game {
    let you = you.active(active);
    let mut game = place(more, with_ability(text), no_card(), you, opponent).build();
    activate(&mut game);
    answer(&mut game, picks);
    game
}

/// 手札から進化させて、特性を使ったあとの場面。バトルポケモンは [`PLAIN`]。
fn evolved(text: &str, you: Side, opponent: Side, picks: &[CardId]) -> Game {
    let mut holder = with_ability(text);
    holder.stage = Stage::Stage1;
    holder.evolves_from = Some("ふつうのポケモン".to_owned());
    let you = you.active(PLAIN).hand([HOLDER]);
    let mut game = place(Vec::new(), holder, no_card(), you, opponent).build();
    let (card, target) = (game.in_hand(YOU, HOLDER), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    activate(&mut game);
    answer(&mut game, picks);
    game
}

/// 手札からベンチに出して、特性を使ったあとの場面。
fn benched(more: Vec<CardData>, text: &str, you: Side, opponent: Side, picks: &[CardId]) -> Game {
    let you = you.hand([HOLDER]);
    let mut game = place(more, with_ability(text), no_card(), you, opponent).build();
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    activate(&mut game);
    answer(&mut game, picks);
    game
}

/// 働いている特性を持つ [`HOLDER`] が自分のベンチにいて、`user` が 100 ダメージのワザを使ったあとの場面。
fn passive_hit(more: Vec<CardData>, text: &str, user: PokemonSpec, target: PokemonSpec) -> u16 {
    let you = Side::new().active(user).bench(HOLDER);
    let opponent = Side::new().active(target);
    let mut game = place(more, with_ability(text), no_card(), you, opponent).build();
    hit(&mut game);
    counters(&game, OPPONENT)
}

/// 特性を持つ [`HOLDER`] が相手のベンチかバトル場にいて、`user` の 100 ダメージのワザを受けたあとのダメカン。
fn defended(more: Vec<CardData>, text: &str, user: CardId, target: PokemonSpec) -> u16 {
    let you = Side::new().active(user);
    let opponent = Side::new().active(target).bench(HOLDER);
    let mut game = place(more, with_ability(text), no_card(), you, opponent).build();
    hit(&mut game);
    counters(&game, OPPONENT)
}

fn energies(game: &Game) -> Vec<usize> {
    attached(game, YOU)
}

fn deck(cards: &[CardId]) -> Side {
    Side::new().deck(cards.iter().copied())
}

// --- 山札 ---

#[test]
fn one_of_two_kinds_is_searched() {
    let text = "自分の山札からたねポケモンを2枚まで、または基本エネルギーを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    for (option, found) in [(0, LEAF), (1, FIRE)] {
        let you = deck(&[LEAF, LEAF, LEAF, FIRE, FIRE, FIRE]).active(PLAIN);
        let mut game = item(text, you, plain(), &[]);
        game.choose_option(option);
        assert_eq!(offered(&mut game), [found]);
        answer(&mut game, &[found, found]);
        assert_eq!(game.ids(YOU, Zone::Hand), [found, found]);
    }
}

#[test]
fn the_hand_is_discarded_for_a_search() {
    let text = "自分の手札をすべてトラッシュし、自分の山札からトレーナーズを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let you = deck(&[ITEM, FIRE, SUPPORTER])
        .active(PLAIN)
        .hand([GRASS, LEAF]);
    let game = item(text, you, plain(), &[ITEM, SUPPORTER]);
    assert_eq!(hand(&game, YOU), [ITEM, SUPPORTER]);
    assert_eq!(discard(&game, YOU), [CARD, GRASS, LEAF]);
}

#[test]
fn cards_are_chosen_from_the_top_of_the_deck() {
    let text = "自分の山札を上から7枚見て、その中から水ポケモンと水エネルギーを好きなだけ選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。";
    let more = vec![typed(FIRST, "みず", EnergyType::Water)];
    let you = deck(&[FIRST, WATER, FIRE, WATER, LEAF, FIRE, FIRE, WATER]).active(PLAIN);
    let game = item_with(more, text, you, plain(), &[FIRST, WATER, WATER]);
    assert_eq!(hand(&game, YOU), [WATER, WATER, FIRST]);
    assert_eq!(deck_size(&game, YOU), 5);

    let text = "自分の山札を上から5枚見て、その中からカードを好きなだけ選び、トラッシュする。残りのカードは好きな順番に入れ替えて、山札の上にもどす。";
    let you = deck(&[FIRE, GRASS, LEAF, EX, PLAIN, WATER]).active(PLAIN);
    let game = item(text, you, plain(), &[GRASS, LEAF]);
    assert_eq!(discard(&game, YOU), [CARD, GRASS, LEAF]);
    let deck = game.state().zones(YOU).deck();
    assert_eq!((deck.len(), game.id_of(deck[0])), (4, WATER));
}

#[test]
fn energies_on_top_of_the_deck_are_attached() {
    let looks = "自分の山札を上から5枚見て、その中から基本エネルギーを好きなだけ選び、";
    let rest = "残りのカードは山札にもどして切る。";
    let you = || deck(&[FIRE, LEAF, GRASS, SPECIAL, FIRE, WATER]).bench(PLAIN);
    let text = format!("{looks}このポケモンにつける。{rest}");
    let picks = [FIRE, GRASS, FIRE];
    let game = Attack::new().game(NONE, &text, you(), plain(), &picks);
    assert_eq!(energies(&game), [3, 0]);
    let text = format!("{looks}自分のポケモン1匹につける。{rest}");
    let game = Attack::new().game(NONE, &text, you(), plain(), &[FIRE, GRASS, FIRE, PLAIN]);
    assert_eq!(energies(&game), [0, 3]);

    let text =
        "自分の山札を上から3枚トラッシュし、その中のエネルギーをすべて、このポケモンにつける。";
    let you = || deck(&[FIRE, LEAF, SPECIAL, GRASS]);
    let game = Attack::new().game(NONE, text, you(), plain(), &[]);
    assert_eq!(energies(&game), [2]);
    assert_eq!(discard(&game, YOU), [LEAF]);

    let text = "自分の山札を上から5枚トラッシュし、その中にあるエネルギーをすべて、ベンチの闘ポケモンに好きなようにつける。";
    let more = vec![typed(FIRST, "とう", EnergyType::Fighting)];
    let you = deck(&[FIRE, LEAF, FIRE, GRASS, LEAF, FIRE])
        .active(PLAIN)
        .bench(FIRST);
    let game = item_with(more, text, you, plain(), &[]);
    assert_eq!(energies(&game), [0, 3]);
}

#[test]
fn the_bottom_of_the_deck_is_moved_to_the_top() {
    let text = "自分の山札を下から3枚見て、好きな順番に入れ替えて、山札の上にもどす。";
    let you = deck(&[FIRE, FIRE, GRASS, LEAF, EX]).active(PLAIN);
    let game = item(text, you, plain(), &[]);
    let deck = game.state().zones(YOU).deck();
    let top = deck.iter().rev().take(3).map(|&card| game.id_of(card));
    assert_eq!(sorted(top.collect()), [EX, GRASS, LEAF]);
}

#[test]
fn both_decks_change() {
    let text = "おたがいのプレイヤーは、それぞれ自分の山札を上から1枚オモテにして、相手に見せて、手札に加える。";
    let game = Attack::new().game(NONE, text, deck(&[GRASS, FIRE]), plain(), &[]);
    assert_eq!(game.ids(YOU, Zone::Hand), [GRASS]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand).first(), Some(&FIRE));

    let text = "おたがいの山札を上から1枚ずつトラッシュする。";
    let game = Attack::new().game(NONE, text, deck(&[GRASS, FIRE]), plain(), &[]);
    assert_eq!(game.ids(YOU, Zone::Discard), [GRASS]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [FIRE]);

    let text = "このポケモンについている炎エネルギーの数ぶん、相手の山札を上からトラッシュする。";
    let active = pokemon(HOLDER).energies([FIRE, GRASS, FIRE]);
    let game = Attack::by(active).game(NONE, text, Side::new(), plain(), &[]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard).len(), 2);
}

/// オモテが無ければ、山札を見ることも切ることもしない。
#[test]
fn heads_decide_how_many_cards_are_searched() {
    let text = "コインを2回投げ、オモテの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。そして山札を切る。";
    for (coins, found) in [
        ([Heads, Heads], 2),
        ([Heads, Tails], 1),
        ([Tails, Tails], 0),
    ] {
        let game = flipped(&coins, text, deck(&[LEAF; 4]), &vec![LEAF; found]);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), found);
    }
    let text = "コインを2回投げ、オモテの数ぶんまで、自分の山札から草ポケモンを選び、ベンチに出す。そして山札を切る。";
    let attack = Attack::new().coins(&[Heads, Heads]);
    let you = deck(&[LEAF, PLAIN, LEAF]);
    let game = attack.game(NONE, text, you, plain(), &[LEAF, LEAF]);
    assert_eq!(on_bench(&game, YOU), [0, 0]);
    let text = "このポケモンについているエネルギーの数ぶんまで、自分の山札からトレーナーズを選び、相手に見せて、手札に加える。そして山札を切る。";
    let attack = Attack::by(pokemon(HOLDER).energies([FIRE; 2]));
    let you = deck(&[ITEM, ITEM, TOOL, FIRE]);
    let game = attack.game(NONE, text, you, plain(), &[ITEM, TOOL]);
    assert_eq!(hand(&game, YOU), [TOOL, ITEM]);
}

#[test]
fn a_supporter_is_put_on_top_of_the_deck() {
    let text = "自分の番に1回使える。自分の山札からサポートを1枚選び、相手に見せる。残りの山札を切り、選んだカードを山札の上にもどす。";
    let you = deck(&[FIRE, SUPPORTER, FIRE, FIRE]);
    let game = ability_with(
        Vec::new(),
        text,
        HOLDER.into(),
        [you, plain()],
        &[SUPPORTER],
    );
    let deck = game.state().zones(YOU).deck();
    assert_eq!(game.id_of(*deck.last().unwrap()), SUPPORTER);
    assert_eq!(deck.len(), 4);
}

// --- 手札 ---

#[test]
fn hands_are_discarded() {
    // 1 枚は必ずトラッシュする
    let text = "自分の山札を3枚引く。その後、自分の手札を3枚まで選び、トラッシュする。（必ず1枚はトラッシュする。）";
    let you = deck(&[FIRE; 4]).active(PLAIN).hand([GRASS]);
    let game = item(text, you, plain(), &[GRASS]);
    assert_eq!(discard(&game, YOU), [CARD, GRASS]);
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE; 3]);

    let text = "自分の番に1回使える。おたがいのプレイヤーは、それぞれ自分の手札を1枚選び、トラッシュする。（トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）";
    let sides = [Side::new().hand([GRASS, LEAF]), plain().hand([EX, WATER])];
    let game = ability_with(Vec::new(), text, HOLDER.into(), sides, &[WATER, GRASS]);
    assert_eq!(discard(&game, YOU), [GRASS]);
    assert_eq!(discard(&game, OPPONENT), [WATER]);

    let text = "相手の手札を見て、その中からトレーナーズを1枚選び、トラッシュする。";
    let opponent = plain().hand([EX, ITEM, SUPPORTER]);
    let game = Attack::new().game(NONE, text, Side::new(), opponent, &[SUPPORTER]);
    assert_eq!(discard(&game, OPPONENT), [SUPPORTER]);
}

#[test]
fn energies_in_the_opponents_hand_go_back_to_the_deck() {
    let text = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを2枚選び、相手の山札にもどして切る。";
    let opponent = plain().hand([FIRE, EX, SPECIAL, GRASS]);
    let game = evolved(text, Side::new(), opponent, &[SPECIAL, GRASS]);
    assert_eq!(hand(&game, OPPONENT), [EX, FIRE]);
    assert_eq!(deck_size(&game, OPPONENT), 8);
}

#[test]
fn hands_are_shown_and_drawn() {
    let text = "おたがいのプレイヤーは、それぞれ、自分の手札をオモテにして、おたがいに見せ合う。自分の山札を3枚引く。";
    let you = deck(&[FIRE; 4]).active(PLAIN).hand([GRASS]);
    let game = item(text, you, plain().hand([EX, LEAF]), &[]);
    let known = |viewer, owner| {
        let seen = game.state().observe(viewer);
        let known = seen.player(owner).hand().known().iter();
        known.map(|card| card.id()).collect::<Vec<_>>()
    };
    assert_eq!(sorted(known(YOU, OPPONENT)), [EX, LEAF]);
    assert_eq!(known(OPPONENT, YOU), [GRASS]);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 4);

    let sides = || (deck(&[FIRE; 6]).hand([GRASS]), plain().hand([LEAF; 3]));
    let text = "自分の手札が、相手の手札の枚数より1枚多くなるように、山札を引く。";
    let (you, opponent) = sides();
    let game = item(text, you.active(PLAIN), opponent, &[]);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 4);
    let text = "自分の手札が、相手の手札と同じ枚数になるように、山札を引く。";
    let (you, opponent) = sides();
    let game = Attack::new().game(NONE, text, you, opponent, &[]);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 3);
    let text = "相手は相手自身の手札をすべて山札にもどして切る。その後、相手は相手自身のサイドの残り枚数ぶん、山札を引く。";
    let game = item(text, plain(), plain().hand([LEAF; 2]), &[]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), 6);
    assert_eq!(deck_size(&game, OPPONENT), 2);
}

// --- トラッシュ ---

#[test]
fn cards_come_back_from_the_discard_pile() {
    let two =
        "自分のトラッシュからポケモンを2枚までと、基本エネルギーを2枚まで選び、相手に見せて、";
    let note = "（ポケモンまたは基本エネルギーのどちらかだけでもよい。）";
    let discarded = || plain().discard([LEAF, EX, FIRE, SPECIAL, GRASS]);
    let text = format!("{two}手札に加える。{note}");
    let game = item(&text, discarded(), plain(), &[LEAF, EX, FIRE]);
    assert_eq!(hand(&game, YOU), [EX, FIRE, LEAF]);
    let text = format!("{two}山札にもどして切る。{note}");
    let game = item(&text, discarded(), plain(), &[LEAF, FIRE]);
    assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [FIRE, LEAF]);

    let text =
        "自分のトラッシュからHPが「90」以下のポケモンを2枚まで選び、相手に見せて、手札に加える。";
    let game = item(text, discarded(), plain(), &[LEAF]);
    assert_eq!(hand(&game, YOU), [LEAF]);

    let text = "自分のトラッシュから特殊エネルギーを2枚選び、相手に見せてから、山札にもどす。そして山札を切る。";
    let you = plain().discard([SPECIAL, FIRE, SPECIAL]);
    let game = item(text, you, plain(), &[SPECIAL, SPECIAL]);
    assert_eq!(game.ids(YOU, Zone::Deck), [SPECIAL, SPECIAL]);

    let text = "自分のトラッシュから「ポケモン」と「ポケモンのどうぐ」と「スタジアム」と「エネルギー」を、それぞれ1枚まで選び、相手に見せて、山札にもどして切る。";
    let you = plain().discard([LEAF, TOOL, FIELD, FIRE, EX]);
    let game = item(text, you, plain(), &[LEAF, TOOL, FIELD, FIRE]);
    assert_eq!(discard(&game, YOU), [EX, CARD]);
}

#[test]
fn heads_bring_cards_to_the_top_of_the_deck() {
    let text = "コインを2回投げ、オモテの数ぶんまで、自分のトラッシュから好きなカードを選び、相手に見せて、好きな順番に入れ替えて、山札の上にもどす。";
    let you = deck(&[FIRE; 2]).discard([LEAF, EX]);
    let game = flipped(&[Heads, Tails], text, you, &[EX]);
    let deck = game.state().zones(YOU).deck();
    assert_eq!(game.id_of(*deck.last().unwrap()), EX);
    assert_eq!(discard(&game, YOU), [CARD, LEAF]);
}

#[test]
fn the_opponents_discard_pile_is_used() {
    let text = "相手のトラッシュからたねポケモンを1枚選び、相手のベンチに出す。";
    let opponent = plain().discard([STAGE1, LEAF, FIRE]);
    let game = item(text, plain(), opponent, &[LEAF]);
    assert_eq!(game.id_of(game.bench(OPPONENT, 0).card()), LEAF);

    let text = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のトラッシュからサポートを1枚選び、相手の手札にもどす。";
    let opponent = plain().discard([SUPPORTER, ITEM]);
    let game = evolved(text, Side::new(), opponent, &[SUPPORTER]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [SUPPORTER]);

    let text = "相手のトラッシュにあるポケモンの枚数ぶんのダメカンを、相手のポケモンに好きなようにのせる。その後、相手のトラッシュにあるポケモンをすべて、相手の山札にもどして切る。";
    let opponent = plain().discard([LEAF, EX, FIRE]);
    let game = Attack::new().game(NONE, text, Side::new(), opponent, &[]);
    assert_eq!(counters(&game, OPPONENT), 2);
    assert_eq!(discard(&game, OPPONENT), [FIRE]);
}

// --- 場のカード ---

#[test]
fn cards_in_play_are_discarded() {
    let text = "場に出ている相手のスタジアムをトラッシュする。";
    let game = Attack::new().game(NONE, text, Side::new(), plain().stadium(FIELD), &[]);
    assert_eq!(discard(&game, OPPONENT), [FIELD]);
    let game = Attack::new().game(NONE, text, Side::new().stadium(FIELD), plain(), &[]);
    assert!(discard(&game, YOU).is_empty());

    let text = "相手の場のポケモンについている「特殊エネルギー」と場に出ている「スタジアム」を1枚ずつ選び、トラッシュする。";
    let opponent = plain().bench(pokemon(LEAF).energies([SPECIAL, FIRE]));
    let game = item(text, plain(), opponent.stadium(FIELD), &[]);
    assert_eq!(discard(&game, OPPONENT), [FIELD, SPECIAL]);

    let text = "相手のバトルポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を1枚ずつ選び、トラッシュする。";
    let active = pokemon(PLAIN).tools([TOOL]).energies([SPECIAL, SPECIAL]);
    let game = Attack::new().game(NONE, text, Side::new(), Side::new().active(active), &[]);
    assert_eq!(discard(&game, OPPONENT), [SPECIAL, TOOL]);

    let text = "相手の場のポケモンについている「ポケモンのどうぐ」を、すべてトラッシュする。";
    let tooled = |id| pokemon(id).tools([TOOL]);
    let opponent = || Side::new().active(tooled(PLAIN)).bench(tooled(LEAF));
    let game = Attack::new().game(NONE, text, Side::new(), opponent(), &[]);
    assert_eq!(discard(&game, OPPONENT), [TOOL, TOOL]);

    let text = "自分の番に、このカードを手札からベンチに出したとき、1回使える。おたがいの場のポケモンについている「ポケモンのどうぐ」を1枚選び、トラッシュする。";
    let you = Side::new().active(tooled(PLAIN));
    let game = benched(Vec::new(), text, you, opponent(), &[TOOL]);
    let tools = discard(&game, YOU).len() + discard(&game, OPPONENT).len();
    assert_eq!(tools, 1);
}

#[test]
fn attached_energies_are_moved() {
    let four = || pokemon(HOLDER).energies([FIRE, GRASS, FIRE, LIGHTNING]);
    let text = "このポケモンについている炎エネルギーを、すべてトラッシュする。";
    let game = Attack::by(four()).game(NONE, text, Side::new(), plain(), &[]);
    assert_eq!(discard(&game, YOU), [FIRE, FIRE]);
    let text = "このポケモンについているエネルギーを、すべて手札にもどす。";
    let game = Attack::by(four()).game(NONE, text, Side::new(), plain(), &[]);
    assert_eq!(hand(&game, YOU), [FIRE, FIRE, GRASS, LIGHTNING]);
    let text = "自分の場のポケモンについている雷エネルギーを3個選び、トラッシュする。";
    let you = Side::new().bench(pokemon(PLAIN).energies([LIGHTNING; 3]));
    let game = Attack::by(four()).game(NONE, text, you, plain(), &[]);
    assert_eq!(discard(&game, YOU), [LIGHTNING; 3]);

    let special = || {
        let bench = pokemon(LEAF).energies([SPECIAL, SPECIAL]);
        let active = pokemon(PLAIN).energies([SPECIAL, FIRE]);
        Side::new().active(active).bench(bench)
    };
    let text = "相手の場のポケモンについている特殊エネルギーを3枚まで選び、トラッシュする。";
    let game = Attack::new().game(NONE, text, Side::new(), special(), &[SPECIAL; 3]);
    assert_eq!(discard(&game, OPPONENT), [SPECIAL; 3]);
    let text = "相手の場のポケモンについている特殊エネルギーを1個選び、相手の山札の下にもどす。";
    let game = item(text, plain(), special(), &[SPECIAL]);
    assert_eq!(game.id_of(game.state().zones(OPPONENT).deck()[0]), SPECIAL);
    let text =
        "相手のベンチポケモンについているエネルギーを1個選び、相手のバトルポケモンにつけ替える。";
    let game = Attack::new().game(NONE, text, Side::new(), special(), &[SPECIAL]);
    assert_eq!(attached(&game, OPPONENT), [3, 1]);
}

#[test]
fn energies_gather_on_one_pokemon() {
    let text = "自分の番に何回でも使える。自分の場のポケモンについているエネルギーを1個選び、このポケモンにつけ替える。";
    let you = Side::new().bench(pokemon(PLAIN).energies([FIRE, GRASS]));
    let sides = [you, plain()];
    let mut game = ability_with(Vec::new(), text, HOLDER.into(), sides, &[GRASS]);
    assert_eq!(energies(&game), [1, 1]);
    activate(&mut game);
    answer(&mut game, &[FIRE]);
    assert_eq!(energies(&game), [2, 0]);

    let text = "自分の場のポケモン1匹についているエネルギーを2個まで選び、自分の別のポケモン1匹につけ替える。";
    let you = Side::new()
        .active(PLAIN)
        .bench(pokemon(LEAF).energies([FIRE, GRASS, FIRE]));
    let game = item(text, you, plain(), &[FIRE, GRASS]);
    assert_eq!(energies(&game), [2, 1]);
}

#[test]
fn energies_are_attached_from_other_places() {
    let text = "自分の番に1回使える。自分のトラッシュから炎エネルギーと闘エネルギーをそれぞれ1枚まで選び、自分のポケモンに好きなようにつける。";
    let you = Side::new().discard([FIRE, FIRE, FIGHTING, GRASS]);
    let sides = [you, plain()];
    let game = ability_with(Vec::new(), text, HOLDER.into(), sides, &[FIRE, FIGHTING]);
    assert_eq!(energies(&game), [2]);
    assert_eq!(discard(&game, YOU), [FIRE, GRASS]);

    let text = "自分の手札から闘エネルギーを2枚まで選び、自分のポケモンに好きなようにつける。";
    let you = Side::new().hand([FIGHTING, FIGHTING, FIGHTING, FIRE]);
    let game = Attack::new().game(NONE, text, you, plain(), &[FIGHTING, FIGHTING]);
    assert_eq!(energies(&game), [2]);

    let text =
        "自分のベンチポケモンを2匹まで選び、トラッシュから「基本炎エネルギー」を1枚ずつつける。";
    let you = Side::new()
        .bench(PLAIN)
        .bench(LEAF)
        .bench(EX)
        .discard([FIRE; 3]);
    let game = Attack::new().game(NONE, text, you, plain(), &[PLAIN, EX]);
    assert_eq!(energies(&game), [0, 1, 0, 1]);
}

// --- 回復とダメカン ---

#[test]
fn conditions_and_damage_are_recovered() {
    let poisoned = |id| {
        pokemon(id)
            .counters(10)
            .condition(SpecialCondition::Poisoned)
    };
    let text = "自分のバトルポケモンの特殊状態を、すべて回復する。";
    let game = item(text, Side::new().active(poisoned(PLAIN)), plain(), &[]);
    assert!(!is(&game, YOU, SpecialCondition::Poisoned));

    let text = "相手のバトルポケモンが特殊状態なら、90ダメージ追加。その後、相手のバトルポケモンの特殊状態をすべて回復する。";
    let opponent = Side::new().active(poisoned(PLAIN));
    let game = Attack::new().game(plus(90), text, Side::new(), opponent, &[]);
    assert_eq!(counters(&game, OPPONENT), 28);
    assert!(!is(&game, OPPONENT, SpecialCondition::Poisoned));

    let text =
        "自分のポケモンを1匹選び、そのポケモンのHPを「60」回復し、特殊状態もすべて回復する。";
    let game = item(text, Side::new().active(poisoned(PLAIN)), plain(), &[PLAIN]);
    assert_eq!(counters(&game, YOU), 4);
    assert!(!is(&game, YOU, SpecialCondition::Poisoned));

    let text = "おたがいのバトルポケモンのHPを、それぞれ「50」回復する。";
    let hurt = || Side::new().active(pokemon(PLAIN).counters(8));
    let game = item(text, hurt(), hurt(), &[]);
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (3, 3));

    let text = "自分の「れんげき」のポケモンを2匹まで選び、HPをそれぞれ「60」回復する。";
    let more = vec![with_tag(FIRST, &[CardTag::RapidStrike])];
    let you = hurt()
        .bench(pokemon(FIRST).counters(7))
        .bench(pokemon(FIRST).counters(9));
    let game = item_with(more, text, you, plain(), &[FIRST, FIRST]);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (8, vec![1, 3])
    );

    let text = "自分のベンチポケモンを1匹選び、HPをすべて回復する。";
    let you = hurt().bench(pokemon(PLAIN).counters(20));
    let game = Attack::by(pokemon(HOLDER).counters(3)).game(NONE, text, you, plain(), &[PLAIN]);
    assert_eq!((counters(&game, YOU), on_bench(&game, YOU)), (3, vec![0]));
}

#[test]
fn counters_are_placed() {
    let text =
        "自分のトラッシュにあるポケモンの枚数ぶんのダメカンを、相手のバトルポケモンにのせる。";
    let you = Side::new().discard([LEAF, FIRE, EX]);
    assert_eq!(Attack::new().hits(NONE, text, you, plain()), 2);

    let text = "ダメカンがのっている相手のベンチポケモン全員に、それぞれダメカンを3個のせる。";
    let opponent = plain().bench(pokemon(PLAIN).counters(1)).bench(EX);
    let game = Attack::new().game(NONE, text, Side::new(), opponent, &[]);
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (0, vec![4, 0])
    );

    let text = "自分の番に1回使える。自分の場のポケモンにのっているダメカンを1個選び、相手の場のポケモンにのせ替える。";
    let you = Side::new().bench(pokemon(PLAIN).counters(2));
    let game = ability_with(
        Vec::new(),
        text,
        HOLDER.into(),
        [you, plain()],
        &[PLAIN, PLAIN],
    );
    assert_eq!(
        (on_bench(&game, YOU), counters(&game, OPPONENT)),
        (vec![1], 1)
    );

    let text =
        "自分のバトルポケモンにのっているダメカンを3個まで選び、相手のバトルポケモンにのせ替える。";
    let active = pokemon(PLAIN).counters(5);
    let mut game = item(text, Side::new().active(active), plain(), &[]);
    if let (_, DecisionKind::EffectChoice { .. }) = game.waiting() {
        let most = *game.decision().choices().last().unwrap();
        game.apply(most);
        answer(&mut game, &[]);
    }
    main_phase(&mut game);
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (2, 3));
}

#[test]
fn both_active_pokemon_are_poisoned_and_asleep() {
    let text = "自分の番に、このカードを手札から出して進化させたとき、1回使える。おたがいのバトルポケモンを、それぞれどくとねむりにする。";
    let game = evolved(text, Side::new(), plain(), &[]);
    for player in [YOU, OPPONENT] {
        assert!(is(&game, player, SpecialCondition::Poisoned));
        assert!(is(&game, player, SpecialCondition::Asleep));
    }
}

// --- ポケモン ---

#[test]
fn pokemon_leave_the_field() {
    // 相手から入れ替える
    let text = "おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。（入れ替えは相手から行う。ベンチがいないプレイヤーは入れ替えをしない。）";
    let game = item(text, plain().bench(LEAF), plain().bench(EX), &[EX, LEAF]);
    assert_eq!(game.id_of(game.active(YOU).card()), LEAF);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), EX);

    let opponent = || {
        Side::new()
            .active(pokemon(PLAIN).energies([FIRE]))
            .bench(LEAF)
    };
    let text = "コインを1回投げオモテなら、相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。";
    let game = Attack::new()
        .coins(&[Heads])
        .game(NONE, text, Side::new(), opponent(), &[]);
    assert_eq!(hand(&game, OPPONENT), [PLAIN, FIRE]);
    let text = "相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。";
    let game = Attack::new().game(NONE, text, Side::new(), opponent(), &[]);
    assert_eq!(deck_size(&game, OPPONENT), 8);

    let text = "ダメカンがのっている自分の無色ポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。";
    let more = vec![typed(FIRST, "むしょく", EnergyType::Colorless)];
    let you = plain()
        .bench(pokemon(FIRST).counters(1).energies([FIRE]))
        .bench(FIRST);
    let game = item_with(more, text, you, plain(), &[FIRST]);
    assert_eq!(hand(&game, YOU), [FIRE, FIRST]);

    let text = "自分のベンチの「ポケモンV」を1匹選び、そのポケモンと、ついているすべてのカードを、トラッシュする。";
    let you = plain().bench(pokemon(FIRST).energies([FIRE])).bench(LEAF);
    let game = item_with(vec![v(FIRST)], text, you, plain(), &[FIRST]);
    assert_eq!(discard(&game, YOU), [CARD, FIRE, FIRST]);

    // 手札にもどすのはポケモンだけ
    let text = "自分のポケモン（「ポケモンV・GX」をのぞく）を1匹選び、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）";
    let you = Side::new()
        .active(FIRST)
        .bench(pokemon(LEAF).energies([FIRE]));
    let game = item_with(vec![v(FIRST)], text, you, plain(), &[LEAF]);
    assert_eq!(hand(&game, YOU), [LEAF]);
    assert_eq!(discard(&game, YOU), [CARD, FIRE]);

    let text = "自分の山札を3枚引く。その後、相手は相手自身のベンチポケモンが3匹になるまで、ポケモンをトラッシュする。";
    let opponent = (0..5).fold(plain(), |side, _| side.bench(LEAF));
    let game = item(text, deck(&[FIRE; 4]).active(PLAIN), opponent, &[]);
    assert_eq!(on_bench(&game, OPPONENT).len(), 3);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 3);
}

// --- ダメージ ---

#[test]
fn damage_reaches_chosen_pokemon() {
    let note = "［ベンチは弱点・抵抗力を計算しない。］";
    let text = format!("相手の「ポケモンV」1匹に、60ダメージ。{note}");
    let opponent = plain().bench(FIRST).bench(LEAF);
    let game = Attack::cards(vec![v(FIRST)]).game(NONE, &text, Side::new(), opponent, &[]);
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (0, vec![6, 0])
    );

    let text = format!("自分のポケモン1匹にも、60ダメージ。{note}");
    let you = Side::new().bench(PLAIN);
    let game = Attack::new().game(Some((100, None)), &text, you, plain(), &[PLAIN]);
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, YOU)),
        (10, vec![6])
    );

    let text =
        format!("ダメカンがのっている相手のベンチポケモン全員にも、それぞれ30ダメージ。{note}");
    let opponent = plain().bench(pokemon(PLAIN).counters(1)).bench(EX);
    let game = Attack::new().game(Some((100, None)), &text, Side::new(), opponent, &[]);
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (10, vec![4, 0])
    );

    let text = format!("おたがいの場の「ポケモンV・GX」全員に、それぞれ50ダメージ。{note}");
    let you = Side::new().bench(FIRST).bench(PLAIN);
    let opponent = Side::new().active(FIRST).bench(EX);
    let game = Attack::cards(vec![v(FIRST)]).game(NONE, &text, you, opponent, &[]);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (0, vec![5, 0])
    );
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (5, vec![0])
    );
}

#[test]
fn energies_decide_the_damage() {
    let text = "自分の手札から基本エネルギーを好きなだけトラッシュし、トラッシュした基本エネルギーのタイプの数×40ダメージ。";
    let you = Side::new().hand([FIRE, FIRE, GRASS, SPECIAL]);
    let game = Attack::new().game(times(40), text, you, plain(), &[FIRE, FIRE, GRASS]);
    assert_eq!(counters(&game, OPPONENT), 8);
    assert_eq!(game.ids(YOU, Zone::Hand), [SPECIAL]);

    let mixed = || pokemon(HOLDER).energies([FIRE, FIGHTING, FIGHTING, SPECIAL]);
    let text =
        "このポケモンについている闘エネルギーをすべてトラッシュし、その枚数×60ダメージ追加。";
    let game = Attack::by(mixed()).game(plus(60), text, Side::new(), plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 18);
    assert_eq!(discard(&game, YOU), [FIGHTING, FIGHTING]);
    let text = "このポケモンについている基本エネルギーのタイプの数×30ダメージ追加。";
    assert_eq!(
        Attack::by(mixed()).hits(plus(30), text, Side::new(), plain()),
        9
    );
    let text = "自分の場のポケモンについている基本エネルギーのタイプの数×40ダメージ追加。";
    let you = Side::new().bench(pokemon(PLAIN).energies([FIRE, WATER]));
    assert_eq!(Attack::by(mixed()).hits(plus(40), text, you, plain()), 16);
    let text = "自分の場にエネルギーが5個以上あるなら、90ダメージ追加。";
    for (bench, damage) in [(2, 18), (1, 9)] {
        let you = Side::new().bench(pokemon(PLAIN).energies(vec![FIRE; bench]));
        assert_eq!(
            Attack::by(mixed()).hits(plus(90), text, you, plain()),
            damage
        );
    }
}

#[test]
fn the_top_of_the_deck_decides_the_damage() {
    let text = "自分の山札を上から3枚トラッシュし、その中にあるエネルギーの枚数×80ダメージ。";
    let you = deck(&[FIRE, LEAF, SPECIAL, FIRE]);
    assert_eq!(Attack::new().hits(times(80), text, you, plain()), 16);
    let text = "自分の山札を上から1枚トラッシュし、そのカードが炎エネルギーなら、90ダメージ追加。";
    for (top, damage) in [(FIRE, 18), (GRASS, 9)] {
        assert_eq!(
            Attack::new().hits(plus(90), text, deck(&[top]), plain()),
            damage
        );
    }
}

#[test]
fn conditions_add_damage() {
    let bench = |ids: &[CardId]| ids.iter().fold(Side::new(), |side, &id| side.bench(id));
    let text = "自分のベンチポケモンのタイプの数×30ダメージ追加。";
    let you = bench(&[PLAIN, LEAF, PLAIN]);
    assert_eq!(Attack::new().hits(plus(30), text, you, plain()), 9);

    let text = "自分の手札の枚数が、相手の手札の枚数より多いなら、80ダメージ追加。";
    for (count, damage) in [(3, 16), (2, 8)] {
        let you = Side::new().hand(vec![FIRE; count]);
        let opponent = plain().hand([FIRE; 2]);
        assert_eq!(Attack::new().hits(plus(80), text, you, opponent), damage);
    }
    let text = "自分のトラッシュにサポートが1枚もないなら、130ダメージ追加。";
    for (card, damage) in [(ITEM, 14), (SUPPORTER, 1)] {
        let you = Side::new().discard([card]);
        assert_eq!(Attack::new().hits(plus(10), text, you, plain()), damage);
    }
    let text = "自分のベンチポケモンと相手のベンチポケモンの数が同じなら、90ダメージ追加。";
    for (you, damage) in [(vec![PLAIN], 18), (vec![], 9)] {
        let opponent = plain().bench(LEAF);
        assert_eq!(
            Attack::new().hits(plus(90), text, bench(&you), opponent),
            damage
        );
    }
    let text = "自分のベンチポケモンの数が2匹以下なら、140ダメージ追加。";
    for (count, damage) in [(2, 15), (3, 1)] {
        let you = bench(&vec![PLAIN; count]);
        assert_eq!(Attack::new().hits(plus(10), text, you, plain()), damage);
    }
    let text = "自分のベンチの炎ポケモンにダメカンがのっているなら、100ダメージ追加。";
    for (id, damage) in [(PLAIN, 20), (LEAF, 10)] {
        let you = Side::new().bench(pokemon(id).counters(1)).bench(PLAIN);
        assert_eq!(Attack::new().hits(plus(100), text, you, plain()), damage);
    }
    let text = "相手のサイドの残り枚数が4枚・2枚なら、120ダメージ追加。";
    for (prizes, damage) in [(4, 13), (3, 1), (2, 13)] {
        let user = with_text(plus(10), text);
        let you = Side::new().active(HOLDER).prizes([FIRE; 6]);
        let opponent = plain().prizes(vec![FIRE; prizes]);
        let scenario = scenario(user, no_card(), Side::new(), Side::new());
        let mut game = scenario.you(you).opponent(opponent.deck([FIRE; 2])).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[test]
fn names_decide_the_damage() {
    let named = || vec![named_card(FIRST, "フワンテ")];
    let text = "相手のポケモン1匹に、自分の場の「フワンテ」の数×50ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let you = || Side::new().bench(FIRST).bench(FIRST).bench(PLAIN);
    let game = Attack::cards(named()).game(NONE, text, you(), plain().bench(EX), &[EX]);
    assert_eq!(on_bench(&game, OPPONENT), [10]);
    let text = "自分の場の「フワンテ」の数ぶんのダメカンを、相手のポケモン全員に、それぞれのせる。";
    let game = Attack::cards(named()).game(NONE, text, you(), plain().bench(EX), &[]);
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (2, vec![2])
    );
    let text = "自分の場の「フワンテ」の数ぶん、相手の山札を上からトラッシュする。";
    let game = Attack::cards(named()).game(NONE, text, you(), plain(), &[]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard).len(), 2);
    let text = "自分の手札から「フワンテ」を好きなだけ相手に見せて、その枚数×60ダメージ。";
    let hand = Side::new().hand([FIRST, PLAIN, FIRST]);
    let game = Attack::cards(named()).game(times(60), text, hand, plain(), &[FIRST, FIRST]);
    assert_eq!(counters(&game, OPPONENT), 12);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 3);
    let text = "自分のトラッシュにある「フワンテ」と「スピアー」の枚数×30ダメージ追加。";
    let discarded = Side::new().discard([FIRST, BEE, LEAF, FIRST]);
    assert_eq!(
        Attack::cards(named()).hits(plus(30), text, discarded, plain()),
        12
    );

    let text = "このポケモンに「基本炎エネルギー」がついているなら、60ダメージ追加。";
    for (energy, damage) in [(FIRE, 12), (GRASS, 6)] {
        let attack = Attack::by(pokemon(HOLDER).energies([energy]));
        assert_eq!(attack.hits(plus(60), text, Side::new(), plain()), damage);
    }
    let mut field = trainer(FIRST.0, TrainerKind::Stadium, NOT_TESTED);
    if let CardData::Trainer(field) = &mut field {
        field.name = "れいのスタジアム".to_owned();
    }
    let text = "場に「れいのスタジアム」が出ているなら、60ダメージ追加。";
    for (stadium, damage) in [(FIRST, 12), (FIELD, 6)] {
        let attack = Attack::cards(vec![field.clone()]);
        let opponent = plain().stadium(stadium);
        assert_eq!(attack.hits(plus(60), text, Side::new(), opponent), damage);
    }
}

#[test]
fn knocking_out_a_basic_pokemon_takes_another_prize() {
    let text = "このワザのダメージで、相手のたねポケモンがきぜつしたなら、サイドを1枚多くとる。";
    for (target, prizes) in [(LEAF, 4), (STAGE1, 5)] {
        let opponent = Side::new().active(pokemon(target).counters(5)).bench(PLAIN);
        let opponent = if target == STAGE1 {
            Side::new()
                .active(pokemon(STAGE1).counters(25))
                .bench(PLAIN)
        } else {
            opponent
        };
        let mut game = Attack::new().game(Some((100, None)), text, Side::new(), opponent, &[]);
        finish_knock_outs(&mut game);
        assert_eq!(game.ids(YOU, Zone::Prizes).len(), prizes);
    }
}

/// ワザを失敗させる条件と、相手をきぜつさせる条件。
#[test]
fn conditions_decide_the_result() {
    let text = "自分のサイドの残り枚数が6枚・4枚・2枚なら、このワザは失敗。";
    assert_eq!(
        Attack::new().hits(Some((100, None)), text, Side::new(), plain()),
        0
    );
    let text = "相手のバトルポケモンの残りHPが「100」以下なら、そのポケモンをきぜつさせる。";
    for (count, knocked_out) in [(20, true), (19, false)] {
        let opponent = Side::new()
            .active(pokemon(PLAIN).counters(count))
            .bench(LEAF);
        let mut game = Attack::new().game(NONE, text, Side::new(), opponent, &[]);
        finish_knock_outs(&mut game);
        assert_eq!(discard(&game, OPPONENT).contains(&PLAIN), knocked_out);
    }
}

/// 条件を満たすと、引く枚数が変わる。
#[test]
fn conditions_decide_how_many_cards_are_drawn() {
    let you = |cards: usize| deck(&[FIRE; 12]).hand(vec![GRASS; cards]);
    let text = "自分の山札を2枚引く。相手のサイドの残り枚数が5枚・3枚・1枚なら、さらに2枚引く。";
    let game = item(text, you(0).active(PLAIN), plain(), &[]);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 2);
    let text = "自分の山札を2枚引く。自分のバトルポケモンが名前に「ヒスイ」とつくポケモンなら、さらに2枚引く。";
    for (active, count) in [(FIRST, 4), (PLAIN, 2)] {
        let more = vec![named_card(FIRST, "ヒスイ ゾロア")];
        let game = item_with(more, text, you(0).active(active), plain(), &[]);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), count);
    }
    let text = "自分の手札をすべて山札にもどして切る。その後、山札を4枚引く。自分の場のポケモンがバトルポケモンだけなら、引く枚数は8枚になる。";
    for (side, count) in [(you(2), 8), (you(2).bench(LEAF), 4)] {
        let game = item(text, side.active(PLAIN), plain(), &[]);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), count);
    }
}

// --- 働きつづける効果 ---

/// 自分と相手の場にいる、特性を持つ [`HOLDER`] と、相手の場のポケモンの間で、ワザのダメージが変わる。
#[test]
fn passives_change_the_damage() {
    let vmax = || with_tag(FIRST, &[CardTag::V, CardTag::VMax, CardTag::RuleBox]);
    let text = "このポケモンがベンチにいるかぎり、自分のポケモンが使うワザの、相手のバトル場の「ポケモンVMAX」へのダメージは「+30」される。";
    for (target, damage) in [(FIRST, 13), (PLAIN, 10)] {
        assert_eq!(
            passive_hit(vec![vmax()], text, PLAIN.into(), target.into()),
            damage
        );
    }
    let text = "このポケモンがいるかぎり、自分の「いちげき」のポケモンが使うワザのダメージは、相手のバトルポケモンの抵抗力を計算しない。";
    let mut resists = named(SECOND, "ていこうりょくのポケモン", 300);
    resists.resistance = Some(Resistance {
        energy_type: EnergyType::Fire,
        minus: 30,
    });
    let more = || {
        vec![
            with_tag(FIRST, &[CardTag::SingleStrike]),
            CardData::Pokemon(resists.clone()),
        ]
    };
    for (user, damage) in [(FIRST, 10), (PLAIN, 7)] {
        assert_eq!(
            passive_hit(more(), text, user.into(), SECOND.into()),
            damage
        );
    }

    let text = "このポケモンが相手の「ポケモンV」から受けるワザのダメージは「-100」される。";
    for (user, damage) in [(FIRST, 0), (PLAIN, 10)] {
        assert_eq!(defended(vec![v(FIRST)], text, user, HOLDER.into()), damage);
    }
    let text = "このポケモンがいるかぎり、自分のポケモン全員が、相手の「ポケモンV」から受けるワザのダメージは「-20」される。";
    for (user, damage) in [(FIRST, 8), (PLAIN, 10)] {
        assert_eq!(defended(vec![v(FIRST)], text, user, PLAIN.into()), damage);
    }
    let text = "このポケモンがいるかぎり、鋼エネルギーがついている自分のたねポケモン全員は、相手の「ポケモンV」からワザのダメージを受けない。";
    let metal = || named_energy(SECOND, "基本鋼エネルギー", EnergyType::Metal);
    for (energy, damage) in [(SECOND, 0), (FIRE, 10)] {
        let target = pokemon(PLAIN).energies([energy]);
        assert_eq!(
            defended(vec![v(FIRST), metal()], text, FIRST, target),
            damage
        );
    }
}

#[test]
fn a_knock_out_by_pokemon_v_gives_no_prize() {
    let text = "このポケモンが、相手の「ポケモンV」からワザのダメージを受けてきぜつしても、相手はサイドをとれない。";
    for (user, prizes) in [(FIRST, 6), (PLAIN, 5)] {
        let opponent = Side::new()
            .active(pokemon(HOLDER).counters(15))
            .bench(PLAIN);
        let you = Side::new().active(user);
        let holder = with_ability(text);
        let mut game = place(vec![v(FIRST)], holder, no_card(), you, opponent).build();
        hit(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(game.ids(YOU, Zone::Prizes).len(), prizes);
    }
}

/// 無色エネルギーが 3 個要るワザを使えるか。
#[test]
fn colorless_costs_become_smaller() {
    let v = |id| with_tag(id, &[CardTag::V, CardTag::RuleBox]);
    let style = |id, tag| with_tag(id, &[tag]);
    for (text, more) in [
        (
            "相手の場の「ポケモンV」の数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。",
            [v(FIRST), v(SECOND), v(THIRD)],
        ),
        (
            "相手の場の「いちげき」「れんげき」「フュージョン」のポケモンの数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。",
            [
                style(FIRST, CardTag::SingleStrike),
                style(SECOND, CardTag::RapidStrike),
                style(THIRD, CardTag::FusionStrike),
            ],
        ),
        (
            "相手の場に「ポケモンVMAX」がいるなら、このポケモンがワザを使うためのエネルギーは、無色エネルギー3個ぶん少なくなる。",
            [
                with_tag(FIRST, &[CardTag::V, CardTag::VMax, CardTag::RuleBox]),
                v(SECOND),
                v(THIRD),
            ],
        ),
    ] {
        for (bench, usable) in [(vec![FIRST, SECOND, THIRD], true), (vec![LEAF], false)] {
            let mut holder = with_ability(text);
            holder.attacks[0].cost = vec![EnergyType::Colorless; 3];
            let opponent = bench.iter().fold(plain(), |side, &id| side.bench(id));
            let you = Side::new().active(HOLDER);
            let mut game = place(more.to_vec(), holder, no_card(), you, opponent).build();
            assert_eq!(!game.offered_attacks().is_empty(), usable, "{text}");
        }
    }
}

#[test]
fn special_conditions_are_prevented() {
    let poison = "相手のバトルポケモンをどくにする。";
    let user = with_text(None, poison);
    let mut guard = named(FIRST, "まもるポケモン", 300);
    guard.abilities.push(ability(
        "このポケモンがいるかぎり、自分のポケモン全員は、特殊状態にならず、受けている特殊状態は、すべて回復する。",
    ));
    for (bench, poisoned) in [(FIRST, false), (LEAF, true)] {
        let more = vec![CardData::Pokemon(guard.clone())];
        let you = Side::new().active(HOLDER);
        let opponent = plain().bench(bench);
        let mut game = place(more, user.clone(), no_card(), you, opponent).build();
        hit(&mut game);
        assert_eq!(is(&game, OPPONENT, SpecialCondition::Poisoned), poisoned);
    }
    // スタジアムが出たときに、受けているこんらんも回復する
    let text = "おたがいのポケモン全員は、こんらんにならず、受けているこんらんは、すべて回復する。";
    let card = trainer(CARD.0, TrainerKind::Stadium, text);
    let confused = || Side::new().active(pokemon(PLAIN).condition(SpecialCondition::Confused));
    let you = confused().hand([CARD]);
    let mut game = scenario(holder(), card, you, confused()).build();
    play(&mut game);
    for player in [YOU, OPPONENT] {
        assert!(!is(&game, player, SpecialCondition::Confused));
    }
}

/// 番と番の間に、どくとやけどでのせるダメカン。
#[test]
fn poison_and_burns_hurt_more() {
    for (text, condition, count) in [
        (
            "このポケモンがいるかぎり、相手のバトルポケモンは、どくでのせるダメカンの数が2個多くなる。",
            SpecialCondition::Poisoned,
            3,
        ),
        (
            "このポケモンがいるかぎり、相手のバトルポケモンは、やけどでのせるダメカンの数が4個になる。",
            SpecialCondition::Burned,
            4,
        ),
    ] {
        let you = Side::new().active(PLAIN).bench(HOLDER);
        let opponent = Side::new().active(pokemon(PLAIN).condition(condition));
        let scenario = scenario(with_ability(text), no_card(), you, opponent);
        let mut game = scenario.coins([Tails]).build();
        game.end_turn();
        game.decision();
        assert_eq!(counters(&game, OPPONENT), count);
    }
}

/// 「」の中は、特性の名前。
#[test]
fn abilities_of_the_opponent_are_lost() {
    let text = "このポケモンがバトル場にいるかぎり、相手の場のポケモンの特性（「かがくへんかガス」をのぞく）は、すべてなくなる。";
    for (name, usable) in [("べつのとくせい", false), ("かがくへんかガス", true)] {
        let mut gifted = named(FIRST, "ふえるポケモン", 300);
        gifted
            .abilities
            .push(ability("自分の番に1回使える。自分の山札を1枚引く。"));
        gifted.abilities[0].name = name.to_owned();
        let you = deck(&[FIRE; 3]).active(FIRST);
        let opponent = Side::new().active(HOLDER);
        let more = vec![CardData::Pokemon(gifted)];
        let mut game = place(more, with_ability(text), no_card(), you, opponent).build();
        assert_eq!(ability_offered(&mut game).is_some(), usable);
    }
}

/// 効果をかけた番が終わるまで続く。
#[test]
fn abilities_are_lost_until_the_end_of_the_turn() {
    let guard = "このポケモンは、相手の「ポケモンex」からワザのダメージを受けない。";
    let mut protected = named(FIRST, "まもられるポケモン", 300);
    protected.abilities.push(ability(guard));
    let text = "この番の終わりまで、相手のバトルポケモンの特性は、すべてなくなる。（新しくバトル場に出したポケモンもふくむ。）";
    for (plays, damage) in [(true, 10), (false, 0)] {
        let card = trainer(CARD.0, TrainerKind::Item, text);
        let you = Side::new().active(EX).hand([CARD]);
        let opponent = Side::new().active(FIRST);
        let more = vec![CardData::Pokemon(protected.clone())];
        let mut game = place(more, holder(), card, you, opponent).build();
        if plays {
            play(&mut game);
        }
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[test]
fn retreating_costs_more() {
    // [`PLAIN`] のにげるためのエネルギーは 1 個
    let text =
        "次の相手の番、このワザを受けたポケモンは、にげるためのエネルギーが、1個ぶん多くなる。";
    for (count, retreats) in [(1, false), (2, true)] {
        let opponent = Side::new()
            .active(pokemon(PLAIN).energies(vec![FIRE; count]))
            .bench(LEAF);
        let mut game = Attack::new().game(NONE, text, Side::new(), opponent, &[]);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.offers(Choice::Retreat), retreats);
    }
    let text = "おたがいのバトルポケモンのにげるためのエネルギーは、それぞれ2個ぶん多くなる。";
    for (count, retreats) in [(2, false), (3, true)] {
        let card = trainer(CARD.0, TrainerKind::Stadium, text);
        let you = Side::new().active(pokemon(PLAIN).energies(vec![FIRE; count]));
        let mut game = scenario(holder(), card, you.bench(LEAF).stadium(CARD), plain()).build();
        assert_eq!(game.offers(Choice::Retreat), retreats);
    }
}

#[test]
fn the_opponent_cannot_evolve_from_the_hand() {
    let text = "次の相手の番、相手は手札からポケモンを出して進化させられない。";
    let opponent = plain().hand([STAGE1]);
    let mut game = Attack::new().game(NONE, text, Side::new(), opponent, &[]);
    let (card, target) = (game.in_hand(OPPONENT, STAGE1), game.active(OPPONENT).card());
    assert!(!game.offers(Choice::Evolve { card, target }));
}

#[test]
fn a_pokemon_is_protected_until_the_end_of_the_opponents_turn() {
    let text = "自分の番に、このカードを手札から出して進化させたとき、1回使える。次の相手の番の終わりまで、このポケモンは、相手のポケモンからワザのダメージや効果を受けない。";
    let mut game = evolved(text, deck(&[FIRE; 3]), plain(), &[]);
    game.end_turn();
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 0);
    game.end_turn();
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 10);
}

/// 相手がとったサイドの枚数で増える。
#[test]
fn prizes_the_opponent_took_add_damage() {
    let text = "この番、自分の「いちげき」のポケモンが使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+20」される。";
    let more = vec![with_tag(FIRST, &[CardTag::SingleStrike])];
    let card = trainer(CARD.0, TrainerKind::Supporter, text);
    let scenario = place(more, holder(), card, Side::new(), Side::new());
    let you = Side::new().active(FIRST).hand([CARD]).prizes([FIRE; 6]);
    let opponent = plain().prizes([FIRE; 4]).deck([FIRE; 3]);
    let mut game = scenario.you(you).opponent(opponent).build();
    play(&mut game);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 14);
}

/// 進化前のワザを使うにも、そのワザのエネルギーが要る。
#[test]
fn a_tool_gives_the_attacks_of_earlier_stages() {
    let text = "このカードをつけているポケモンは、進化前に持っていたワザを、すべて使える。［ワザを使うためのエネルギーは必要。］";
    let mut stage1 = evolution(FIRST, "しんかしたポケモン", Stage::Stage1, "ためすポケモン");
    stage1.attacks.clear();
    let card = trainer(CARD.0, TrainerKind::Tool, text);
    let you = Side::new().active(HOLDER).hand([CARD, FIRST]);
    let user = with_text(Some((50, None)), "");
    let more = vec![CardData::Pokemon(stage1)];
    let mut game = place(more, user, card, you, plain()).build();
    let (card, target) = (game.in_hand(YOU, FIRST), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    let borrowed = |game: &mut Game| {
        let choices = game.decision().choices().to_vec();
        let attack = |choice: &Choice| matches!(choice, Choice::AttackOf { .. });
        choices.into_iter().find(attack)
    };
    assert_eq!(borrowed(&mut game), None);
    let (tool, to) = (game.in_hand(YOU, CARD), game.active(YOU).card());
    game.apply(Choice::AttachTool { tool, to });
    let attack = borrowed(&mut game).unwrap();
    game.apply(attack);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 5);
}

#[test]
fn a_damaged_pokemon_attacks_with_less_energy() {
    let text = "このワザは、このポケモンにダメカンがのっているなら、悪エネルギー1個で使える。";
    for (count, usable) in [(1, true), (0, false)] {
        let mut user = with_text(Some((100, None)), text);
        user.attacks[0].cost = vec![EnergyType::Darkness, EnergyType::Colorless];
        let active = pokemon(HOLDER).counters(count).energies([DARK]);
        let mut game = holder_game(user, active, Side::new(), plain());
        assert_eq!(!game.offered_attacks().is_empty(), usable);
    }
}

// --- 使う条件 ---

/// `text` のトレーナーズを使えるか。
fn playable(kind: TrainerKind, text: &str, you: Side, turn: u32) -> bool {
    let card = trainer(CARD.0, kind, text);
    let scenario = place(Vec::new(), holder(), card, you.hand([CARD]), plain());
    let mut game = scenario.turn(turn).build();
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

#[test]
fn trainers_have_conditions_to_be_played() {
    let supporter = TrainerKind::Supporter;
    let text = "このカードは、後攻プレイヤーの最初の番しか使えず、使ったら、自分の番は終わる。自分の山札から基本エネルギーを1枚選び、自分のポケモンにつける。そして山札を切る。";
    let you = || deck(&[GRASS, LEAF, GRASS]).active(PLAIN);
    assert!(!playable(supporter, text, you(), 4));
    let card = trainer(CARD.0, supporter, text);
    let scenario = place(Vec::new(), holder(), card, you().hand([CARD]), plain());
    let mut game = scenario.turn(2).build();
    game.play(CARD);
    answer(&mut game, &[GRASS]);
    assert_eq!(energies(&game), [1]);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));

    let text = "このカードは、自分の手札がこのカードをふくめて6枚以上なら使えない。相手の場のポケモンの数ぶん、自分の山札を引く。";
    for (count, usable) in [(4, true), (5, false)] {
        let you = deck(&[FIRE; 3]).active(PLAIN).hand(vec![GRASS; count]);
        assert_eq!(playable(TrainerKind::Item, text, you, 3), usable);
    }
    let text = "このカードは、自分の場に特性を持つポケモンがいるなら、使えない。自分の山札にあるトレーナーズを2枚まで、相手に見せてから、手札に加える。そして山札を切る。";
    for (bench, usable) in [(LEAF, true), (GIFTED, false)] {
        let you = deck(&[ITEM, TOOL]).active(PLAIN).bench(bench);
        assert_eq!(playable(supporter, text, you, 3), usable);
    }
    let text = "このカードは、自分の手札から炎エネルギーを1枚トラッシュしなければ使えない。自分の山札を上から7枚見て、その中からカードを2枚まで選び、手札に加える。残りのカードは山札にもどして切る。";
    let you = |card| deck(&[LEAF, EX, ITEM]).active(PLAIN).hand([card]);
    assert!(!playable(supporter, text, you(GRASS), 3));
    let game = item(text, you(FIRE), plain(), &[FIRE, LEAF, EX]);
    assert_eq!(hand(&game, YOU), [EX, LEAF]);
}

/// 番に何回でも、つけるたびに 1 回ずつ使える。
#[test]
fn attaching_an_energy_allows_an_ability() {
    let text = "自分の番に、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。相手のバトルポケモンをこんらんにする。";
    let you = Side::new().active(HOLDER).bench(PLAIN).hand([FIRE, GRASS]);
    let mut game = scenario(with_ability(text), no_card(), you, plain()).build();
    assert_eq!(ability_offered(&mut game), None);
    let active = game.active(YOU).card();
    attach(&mut game, YOU, FIRE, active);
    activate(&mut game);
    main_phase(&mut game);
    assert!(is(&game, OPPONENT, SpecialCondition::Confused));
    assert_eq!(ability_offered(&mut game), None);
}

/// 同じ名前の特性は、この番にもう使っていれば使えない。
#[test]
fn an_ability_on_entering_is_used_once_by_name() {
    let text = "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の手札が6枚になるように、山札を引く。この番、すでに別の「とくせい」を使っていたなら、この特性は使えない。";
    let mut game = benched(
        Vec::new(),
        text,
        deck(&[FIRE; 9]).active(PLAIN).hand([HOLDER]),
        plain(),
        &[],
    );
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 6);
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    main_phase(&mut game);
    assert_eq!(ability_offered(&mut game), None);
}

/// ワザを使ったポケモンのエネルギーが、相手の手札にもどる。
#[test]
fn a_tool_returns_an_energy_of_the_attacker() {
    let text = "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンについているエネルギーを1個選び、相手の手札にもどす。";
    let card = trainer(CARD.0, TrainerKind::Tool, text);
    let you = Side::new().active(pokemon(PLAIN).energies([FIRE, FIRE]));
    let opponent = Side::new().active(pokemon(PLAIN).tools([CARD]));
    let mut game = scenario(holder(), card, you, opponent).build();
    game.use_attack(0);
    answer(&mut game, &[FIRE]);
    assert_eq!(hand(&game, YOU), [FIRE]);
    assert_eq!(energies(&game), [1]);
}

// --- 特殊エネルギー ---

#[test]
fn special_energies_depend_on_the_holder() {
    // 「ポケモンV・GX」についているなら、無色エネルギー 1 個ぶん
    let double = "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。「ポケモンV・GX」についているなら、無色エネルギー1個ぶんとしてはたらく。";
    let energy = |text: &str| {
        CardData::SpecialEnergy(SpecialEnergy {
            id: SECOND,
            name: "ためすエネルギー2".to_owned(),
            expansion: "S1W".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: text.to_owned(),
        })
    };
    let usable = |user: Pokemon, text: &str| {
        let more = vec![CardData::Pokemon(user), energy(text)];
        let you = Side::new().active(pokemon(FIRST).energies([SECOND]));
        let mut game = place(more, holder(), no_card(), you, plain()).build();
        !game.offered_attacks().is_empty()
    };
    let costing = |tags: &[CardTag], cost: &[EnergyType]| {
        let mut user = tagged(named(FIRST, "つかうポケモン", 300), tags.iter().copied());
        user.attacks[0].cost = cost.to_vec();
        user
    };
    let two = [EnergyType::Colorless; 2];
    assert!(usable(costing(&[], &two), double));
    assert!(!usable(
        costing(&[CardTag::V, CardTag::RuleBox], &two),
        double
    ));
    assert!(!usable(
        costing(&[CardTag::Gx, CardTag::RuleBox], &two),
        double
    ));
    assert!(usable(
        costing(&[CardTag::Ex, CardTag::RuleBox], &two),
        double
    ));

    let rapid = "このカードは「れんげき」のポケモンにしかつけられず、「れんげき」のポケモン以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、水闘の2つのタイプのエネルギー2個ぶんとしてはたらく。";
    let cost = [EnergyType::Water, EnergyType::Fighting];
    assert!(usable(costing(&[CardTag::RapidStrike], &cost), rapid));
    let cost = [EnergyType::Fire];
    assert!(!usable(costing(&[CardTag::RapidStrike], &cost), rapid));
}

/// 3 個に足りなくても、のぞめばあるだけトラッシュして、ダメージを追加する（同じ形の「げきりゅうポンプ」の
/// 公式 Q&A）。1 個も無ければ聞かない。
#[test]
fn a_wished_discard_of_three_energies_works_with_fewer() {
    const TEXT: &str = "のぞむなら、このポケモンについている雷エネルギーを3個選び、トラッシュする。その場合、120ダメージ追加。";
    for (count, damage) in [(0, 10), (2, 22), (3, 22)] {
        let holder = with_text(Some((100, PLUS)), TEXT);
        let active = pokemon(HOLDER).energies(vec![LIGHTNING; count]);
        let mut game = scenario(holder, no_card(), Side::new().active(active), plain()).build();
        game.use_attack(0);
        if count > 0 {
            game.apply(Choice::Yes);
        }
        answer(&mut game, &vec![LIGHTNING; count]);
        assert_eq!(counters(&game, OPPONENT), damage, "{count}");
        assert_eq!(discard(&game, YOU).len(), count);
    }
}

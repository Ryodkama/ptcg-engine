//! ソード＆シールド期の残りのカードの、全体の型で書いた効果文のテスト（#289）。

use super::*;

mod small;

type Mark = Option<(u16, Option<DamageMark>)>;

const NONE: Mark = None;
const FIFTH: CardId = CardId(54);

fn plus(base: u16) -> Mark {
    Some((base, PLUS))
}

fn per(base: u16) -> Mark {
    Some((base, TIMES))
}

/// [`HOLDER`] がバトル場にいる自分の側。
fn me() -> Side {
    Side::new().active(HOLDER)
}

/// 山札の 1 枚目が上。
fn deck(cards: &[CardId]) -> Side {
    me().deck(cards.iter().copied())
}

/// `more` のカードと `coins` のコインで始める場面。
#[derive(Default)]
struct Table {
    more: Vec<CardData>,
    coins: Vec<CoinFace>,
}

fn with(more: impl IntoIterator<Item = CardData>) -> Table {
    Table {
        more: more.into_iter().collect(),
        coins: Vec::new(),
    }
}

fn flips(coins: impl IntoIterator<Item = CoinFace>) -> Table {
    Table {
        more: Vec::new(),
        coins: coins.into_iter().collect(),
    }
}

impl Table {
    fn coins(mut self, coins: impl IntoIterator<Item = CoinFace>) -> Self {
        self.coins.extend(coins);
        self
    }

    fn game(self, holder: Pokemon, card: CardData, you: Side, opponent: Side) -> Game {
        let scenario = place(self.more, holder, card, you, opponent);
        scenario.coins(self.coins).build()
    }

    /// バトル場の [`HOLDER`] が、`text` のワザを使ったあと。
    fn attack(self, damage: Mark, text: &str, you: Side, opponent: Side, picks: &[CardId]) -> Game {
        let mut game = self.game(with_text(damage, text), no_card(), you, opponent);
        game.use_attack(0);
        answer(&mut game, picks);
        game
    }

    /// 特性 `text` の [`HOLDER`] がいる場面。
    fn ability(self, text: &str, you: Side, opponent: Side) -> Game {
        self.game(with_ability(text), no_card(), you, opponent)
    }

    /// [`HOLDER`] の特性 `text` を使ったあと。
    fn used(self, text: &str, you: Side, opponent: Side, picks: &[CardId]) -> Game {
        let mut game = self.ability(text, you, opponent);
        activate(&mut game);
        answer(&mut game, picks);
        game
    }

    /// [`PLAIN`] から進化する特性 `text` の [`HOLDER`] が手札にあり、バトルポケモンは [`PLAIN`]。
    fn evolving(self, text: &str, you: Side, opponent: Side) -> Game {
        let mut holder = with_ability(text);
        holder.stage = Stage::Stage1;
        holder.evolves_from = Some("ふつうのポケモン".to_owned());
        self.game(
            holder,
            no_card(),
            you.active(PLAIN).hand([HOLDER]),
            opponent,
        )
    }

    fn evolved(self, text: &str, you: Side, opponent: Side, picks: &[CardId]) -> Game {
        let mut game = self.evolving(text, you, opponent);
        evolve(&mut game, HOLDER);
        activate(&mut game);
        answer(&mut game, picks);
        game
    }

    /// `text` の [`CARD`] が手札にある場面。
    fn item(self, text: &str, you: Side, opponent: Side) -> Game {
        let card = trainer(CARD.0, TrainerKind::Item, text);
        self.game(holder(), card, you.hand([CARD]), opponent)
    }

    /// `text` の [`CARD`] を手札から使ったあと。
    fn played(self, text: &str, you: Side, opponent: Side, picks: &[CardId]) -> Game {
        let mut game = self.item(text, you, opponent);
        game.play(CARD);
        answer(&mut game, picks);
        game
    }

    /// `text` のスタジアムを使ったあと。
    fn stadium(self, text: &str, you: Side, picks: &[CardId]) -> Game {
        let card = trainer(CARD.0, TrainerKind::Stadium, text);
        let mut game = self.game(holder(), card, you.stadium(CARD), plain());
        game.apply(Choice::UseStadium);
        answer(&mut game, picks);
        game
    }

    /// [`CARD`] が `text` のどうぐの場面。
    fn tool(self, text: &str, you: Side, opponent: Side) -> Game {
        let card = trainer(CARD.0, TrainerKind::Tool, text);
        self.game(holder(), card, you, opponent)
    }
}

fn evolve(game: &mut Game, id: CardId) {
    let player = game.decision().player();
    let (card, target) = (game.in_hand(player, id), game.active(player).card());
    game.apply(Choice::Evolve { card, target });
    game.decision();
}

fn has_tag(id: CardId, name: &str, tags: &[CardTag]) -> CardData {
    CardData::Pokemon(tagged(named(id, name, 300), tags.iter().copied()))
}

/// 「ポケモンV」のたねポケモン。
fn v(id: CardId, name: &str) -> CardData {
    has_tag(id, name, &[CardTag::V, CardTag::RuleBox])
}

fn typed(id: CardId, energy_type: EnergyType) -> CardData {
    let mut pokemon = named(id, "タイプのちがうポケモン", 300);
    pokemon.pokemon_type = energy_type;
    CardData::Pokemon(pokemon)
}

fn weak_to_fire(id: CardId, name: &str) -> Pokemon {
    let mut pokemon = named(id, name, 300);
    pokemon.weakness = Some(Weakness {
        energy_type: EnergyType::Fire,
        modifier: WeaknessModifier::Times(2),
    });
    pokemon
}

/// ワザに `cost` が要る [`named_card`]。
fn costly(id: CardId, name: &str, cost: &[EnergyType]) -> CardData {
    let mut pokemon = named(id, name, 300);
    pokemon.attacks[0].cost = cost.to_vec();
    CardData::Pokemon(pokemon)
}

fn named_trainer(id: CardId, kind: TrainerKind, name: &str) -> CardData {
    let mut card = trainer(id.0, kind, NOT_TESTED);
    if let CardData::Trainer(card) = &mut card {
        card.name = name.to_owned();
    }
    card
}

fn special(id: CardId, name: &str, text: &str) -> CardData {
    CardData::SpecialEnergy(SpecialEnergy {
        id,
        name: name.to_owned(),
        expansion: "S8".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: text.to_owned(),
    })
}

/// 山札を 3 枚引くサポート。
fn drawer(id: CardId) -> CardData {
    trainer(id.0, TrainerKind::Supporter, "自分の山札を3枚引く。")
}

/// バトルポケモンのカード。
fn active_id(game: &Game, player: PlayerId) -> CardId {
    game.id_of(game.active(player).card())
}

fn bench_ids(game: &Game, player: PlayerId) -> Vec<CardId> {
    let bench = game.state().zones(player).bench().iter();
    bench.map(|pokemon| game.id_of(pokemon.card())).collect()
}

fn prizes(game: &Game, player: PlayerId) -> usize {
    game.state().zones(player).prizes().len()
}

/// 山札の上から順のカード。
fn from_top(game: &Game, player: PlayerId) -> Vec<CardId> {
    let deck = game.state().zones(player).deck().iter().rev();
    deck.map(|&card| game.id_of(card)).collect()
}

/// 自分の番なら終え、相手がバトルポケモンのワザを使う。
fn struck(game: &mut Game) {
    if game.waiting() == (YOU, DecisionKind::MainAction) {
        game.end_turn();
    }
    game.use_attack(0);
    game.decision();
}

fn playable(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

/// 番のプレイヤーのバトルポケモンにエネルギーをつけ、`to` と入れ替わってにげる。
fn retreat_freely(game: &mut Game, to: CardId) {
    let player = game.decision().player();
    let active = game.active(player).card();
    attach(game, player, FIRE, active);
    retreat(game, to);
}

// --- ワザ ---

#[effect_test(
    "自分の山札を上から6枚オモテにする。その中にある超ポケモンの数×60ダメージ。オモテにした超ポケモンは山札にもどして切る。残りのカードはトラッシュする。"
)]
fn psychic_pokemon_on_top_add_up_and_go_back() {
    const TEXT: &str = "自分の山札を上から6枚オモテにする。その中にある超ポケモンの数×60ダメージ。オモテにした超ポケモンは山札にもどして切る。残りのカードはトラッシュする。";
    let you = deck(&[STAGE1, FIRE, STAGE2, LEAF, FIRE, FIRE, GRASS]);
    let game = with([]).attack(per(60), TEXT, you, plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 12);
    assert_eq!(discard(&game, YOU), [FIRE, FIRE, FIRE, LEAF]);
    assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [STAGE1, STAGE2, GRASS]);
}

#[effect_test(
    "自分の山札を上から5枚オモテにする。その中にあるエネルギーの枚数×80ダメージ。オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。"
)]
fn energies_on_top_add_up_and_are_discarded() {
    const TEXT: &str = "自分の山札を上から5枚オモテにする。その中にあるエネルギーの枚数×80ダメージ。オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。";
    let you = deck(&[FIRE, LEAF, FIRE, ITEM, SPECIAL, GRASS]);
    let game = with([]).attack(per(80), TEXT, you, plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 24);
    assert_eq!(discard(&game, YOU), [FIRE, FIRE, SPECIAL]);
    assert_eq!(deck_size(&game, YOU), 3);
}

#[effect_test(
    "このポケモンについているエネルギーの数ぶんまで、自分の山札から2進化ポケモン（「イオルブ」をのぞく）を選び、ベンチに出す。そして山札を切る。"
)]
fn stage_two_pokemon_come_for_each_energy() {
    const TEXT: &str = "このポケモンについているエネルギーの数ぶんまで、自分の山札から2進化ポケモン（「イオルブ」をのぞく）を選び、ベンチに出す。そして山札を切る。";
    let orbeetle = evolution(SECOND, "イオルブ", Stage::Stage2, "いちしんか");
    let you = Side::new().active(pokemon(HOLDER).energies([FIRE, FIRE]));
    let you = you.deck([STAGE2, SECOND, STAGE1, STAGE2, STAGE2]);
    let more = with([CardData::Pokemon(orbeetle)]);
    let game = more.attack(NONE, TEXT, you, plain(), &[STAGE2, STAGE2]);
    assert_eq!(bench_ids(&game, YOU), [STAGE2, STAGE2]);
}

#[effect_test(
    "コインを1回投げオモテなら、自分の山札から「オノノクス」を1枚選び、この「キバゴ」にのせて進化させる。そして山札を切る。"
)]
fn heads_evolve_over_a_stage() {
    const TEXT: &str = "コインを1回投げオモテなら、自分の山札から「オノノクス」を1枚選び、この「キバゴ」にのせて進化させる。そして山札を切る。";
    let more = [
        CardData::Pokemon(evolution(FIRST, "オノノクス", Stage::Stage2, "オノンド")),
        CardData::Pokemon(evolution(SECOND, "オノンド", Stage::Stage1, "キバゴ")),
    ];
    for (coin, active) in [(Heads, FIRST), (Tails, HOLDER)] {
        let picks: &[CardId] = if coin == Heads { &[FIRST] } else { &[] };
        let mut user = with_text(NONE, TEXT);
        user.name = "キバゴ".to_owned();
        let table = with(more.clone()).coins([coin]);
        let mut game = table.game(user, no_card(), deck(&[FIRST, FIRE]), plain());
        game.use_attack(0);
        answer(&mut game, picks);
        assert_eq!(active_id(&game, YOU), active);
    }
}

#[effect_test(
    "コインを3回投げ、オモテの数ぶんまで自分のポケモンを選ぶ。その後、選んだポケモンから進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。"
)]
fn heads_evolve_as_many_pokemon() {
    const TEXT: &str = "コインを3回投げ、オモテの数ぶんまで自分のポケモンを選ぶ。その後、選んだポケモンから進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。";
    let you = deck(&[STAGE1, STAGE1, STAGE1, FIRE])
        .bench(PLAIN)
        .bench(PLAIN);
    let picks = [PLAIN, PLAIN, STAGE1, STAGE1];
    let game = flips([Heads, Tails, Heads]).attack(NONE, TEXT, you, plain(), &picks);
    assert_eq!(bench_ids(&game, YOU), [STAGE1, STAGE1]);
    assert_eq!(deck_size(&game, YOU), 2);
}

#[effect_test(
    "このポケモンと、ついているすべてのカードを、自分の山札にもどす。その後、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。"
)]
fn the_pokemon_returns_before_the_search() {
    const TEXT: &str = "このポケモンと、ついているすべてのカードを、自分の山札にもどす。その後、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。";
    let you = Side::new()
        .active(pokemon(HOLDER).energies([WATER]))
        .bench(PLAIN);
    let game = with([]).attack(NONE, TEXT, you.deck([FIRE, GRASS]), plain(), &[GRASS]);
    assert_eq!(hand(&game, YOU), [GRASS]);
    assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [HOLDER, FIRE, WATER]);
}

#[effect_test(
    "自分の場のポケモンのタイプの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。そして山札を切る。"
)]
fn a_card_is_taken_for_each_type() {
    const TEXT: &str = "自分の場のポケモンのタイプの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。そして山札を切る。";
    let you = deck(&[FIRE, GRASS, WATER]).bench(LEAF).bench(PLAIN);
    let mut game = with([]).attack(NONE, TEXT, you, plain(), &[GRASS, WATER]);
    assert_eq!(game.waiting().0, OPPONENT);
    assert_eq!(hand(&game, YOU), [GRASS, WATER]);
}

#[effect_test(
    "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。相手のバトルポケモンが「ポケモンV」なら、ベンチに出せるたねポケモンの数は5枚までになる。"
)]
fn more_pokemon_come_against_a_pokemon_v() {
    const TEXT: &str = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。相手のバトルポケモンが「ポケモンV」なら、ベンチに出せるたねポケモンの数は5枚までになる。";
    for (active, found) in [(PLAIN, 1), (FIRST, 3)] {
        let you = deck(&[LEAF, LEAF, LEAF, FIRE]);
        let opponent = Side::new().active(active);
        let more = with([v(FIRST, "ためすV")]);
        let game = more.attack(NONE, TEXT, you, opponent, &vec![LEAF; found]);
        assert_eq!(bench_ids(&game, YOU).len(), found);
    }
}

#[effect_test(
    "自分の山札の残り枚数が1枚になるように上からトラッシュし、その中にあるエネルギーの枚数×30ダメージ追加。"
)]
fn all_but_one_card_are_discarded_for_damage() {
    const TEXT: &str = "自分の山札の残り枚数が1枚になるように上からトラッシュし、その中にあるエネルギーの枚数×30ダメージ追加。";
    let you = deck(&[FIRE, LEAF, FIRE, GRASS, FIRE]);
    let game = with([]).attack(plus(10), TEXT, you, plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 10);
    assert_eq!(deck_size(&game, YOU), 1);
}

#[effect_test(
    "おたがいの山札を上から1枚ずつトラッシュし、その中のエネルギーの枚数×100ダメージ追加。"
)]
fn both_decks_add_damage() {
    const TEXT: &str =
        "おたがいの山札を上から1枚ずつトラッシュし、その中のエネルギーの枚数×100ダメージ追加。";
    for (top, damage) in [(FIRE, 22), (LEAF, 12)] {
        let game = with([]).attack(plus(20), TEXT, deck(&[top]), plain(), &[]);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(discard(&game, OPPONENT), [FIRE]);
    }
}

#[effect_test(
    "自分の山札を上から5枚トラッシュし、その中にあるエネルギーの枚数×50ダメージを、相手のベンチポケモン2匹にそれぞれ与える。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn discarded_energies_hit_two_benched_pokemon() {
    const TEXT: &str = "自分の山札を上から5枚トラッシュし、その中にあるエネルギーの枚数×50ダメージを、相手のベンチポケモン2匹にそれぞれ与える。［ベンチは弱点・抵抗力を計算しない。］";
    let you = deck(&[FIRE, LEAF, GRASS, LEAF, LEAF, FIRE]);
    let opponent = plain().bench(EX).bench(STAGE1).bench(TERA);
    let game = with([]).attack(NONE, TEXT, you, opponent, &[EX, STAGE1]);
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(on_bench(&game, OPPONENT), [10, 10, 0]);
}

#[effect_test("自分の山札を上から6枚までトラッシュする。その後、トラッシュした枚数×30ダメージ。")]
fn the_number_of_discarded_cards_is_chosen() {
    const TEXT: &str =
        "自分の山札を上から6枚までトラッシュする。その後、トラッシュした枚数×30ダメージ。";
    let mut game = with([]).attack(per(30), TEXT, deck(&[FIRE; 8]), plain(), &[]);
    game.choose_option(4);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 12);
    assert_eq!(discard(&game, YOU).len(), 4);
}

#[effect_test("ウラが出るまでコインを投げ、オモテの数×2枚ぶん、相手の山札を上からトラッシュする。")]
fn heads_discard_the_opponents_deck() {
    const TEXT: &str =
        "ウラが出るまでコインを投げ、オモテの数×2枚ぶん、相手の山札を上からトラッシュする。";
    let game = flips([Heads, Heads, Tails]).attack(NONE, TEXT, me(), plain(), &[]);
    assert_eq!(discard(&game, OPPONENT).len(), 4);
}

#[effect_test(
    "おたがいのプレイヤーは、それぞれの山札からカードを2枚、オモテを見せ合いながら引く。"
)]
fn both_players_draw_openly() {
    const TEXT: &str =
        "おたがいのプレイヤーは、それぞれの山札からカードを2枚、オモテを見せ合いながら引く。";
    let you = deck(&[GRASS, LEAF, FIRE]);
    let game = with([]).attack(NONE, TEXT, you, plain(), &[]);
    assert_eq!(hand(&game, YOU), [GRASS, LEAF]);
    let seen = game.state().observe(OPPONENT);
    assert_eq!(seen.player(YOU).hand().known().len(), 2);
    // 相手は、番の始めにもう 1 枚引いている
    assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), 3);
}

/// 公式 Q&A のベロベルト「ベロリンチョイス」：相手が選び、手札が無ければ山札をトラッシュする。
#[effect_test(
    "相手は、相手自身の山札を上から3枚トラッシュする。または、相手は相手自身の手札を3枚選び、トラッシュする。"
)]
fn the_opponent_chooses_what_to_discard() {
    const TEXT: &str = "相手は、相手自身の山札を上から3枚トラッシュする。または、相手は相手自身の手札を3枚選び、トラッシュする。";
    let cards = [GRASS, LEAF, EX, WATER];
    for (option, discarded) in [(0, vec![FIRE; 3]), (1, vec![EX, GRASS, LEAF])] {
        let opponent = plain().hand(cards);
        let mut game = with([]).attack(NONE, TEXT, me(), opponent, &[]);
        assert_eq!(game.decision().player(), OPPONENT);
        game.choose_option(option);
        let picks: &[CardId] = if option == 1 { &[GRASS, LEAF, EX] } else { &[] };
        answer(&mut game, picks);
        assert_eq!(discard(&game, OPPONENT), discarded);
    }
    let game = with([]).attack(NONE, TEXT, me(), plain(), &[]);
    assert_eq!(discard(&game, OPPONENT), [FIRE; 3]);
}

/// 公式 Q&A のビーダル「あんしんダム」と、ベロベルトの「ベロリンチョイス」「ベロベロらんぶ」。
#[effect_test(
    "このポケモンがベンチにいるかぎり、自分の山札は、相手のワザ・特性・グッズ・サポートによる、山札をトラッシュするカードの効果を受けない。"
)]
fn a_kept_deck_is_discarded_only_by_its_owners_choice() {
    const TEXT: &str = "このポケモンがベンチにいるかぎり、自分の山札は、相手のワザ・特性・グッズ・サポートによる、山札をトラッシュするカードの効果を受けない。";
    const MILL: &str = "相手の山札を上から3枚トラッシュする。";
    const CHOICE: &str = "相手は、相手自身の山札を上から3枚トラッシュする。または、相手は相手自身の手札を3枚選び、トラッシュする。";
    let game = |attack: &str, active: CardId, bench: CardId, hand: &[CardId]| {
        let mut user = with_text(NONE, attack);
        user.abilities = with_ability(TEXT).abilities;
        let opponent = Side::new().active(active).bench(bench);
        let opponent = opponent.hand(hand.iter().copied());
        let mut game = with([]).game(user, no_card(), me(), opponent);
        game.use_attack(0);
        game
    };
    let mut kept = game(MILL, PLAIN, HOLDER, &[]);
    kept.decision();
    assert_eq!(discard(&kept, OPPONENT), []);
    let mut active = game(MILL, HOLDER, PLAIN, &[]);
    active.decision();
    assert_eq!(discard(&active, OPPONENT), [FIRE; 3]);
    let mut chosen = game(CHOICE, PLAIN, HOLDER, &[GRASS]);
    chosen.choose_option(0);
    chosen.decision();
    assert_eq!(discard(&chosen, OPPONENT), [FIRE; 3]);
    let mut forced = game(CHOICE, PLAIN, HOLDER, &[]);
    forced.decision();
    assert_eq!(discard(&forced, OPPONENT), [FIRE; 3]);
}

/// 公式 Q&A のビーダル「あんしんダム」と野盗三姉妹：見ることもトラッシュすることもできず、サポートをトラッシュして
/// 終わる。
#[effect_test(
    "このポケモンがベンチにいるかぎり、自分の山札は、相手のワザ・特性・グッズ・サポートによる、山札をトラッシュするカードの効果を受けない。"
)]
fn a_kept_deck_is_not_seen_by_a_supporter() {
    const TEXT: &str = "このポケモンがベンチにいるかぎり、自分の山札は、相手のワザ・特性・グッズ・サポートによる、山札をトラッシュするカードの効果を受けない。";
    const SEARCH: &str = "相手の山札を上から5枚見て、その中からグッズを好きなだけ選び、トラッシュする。残りのカードは山札にもどして切る。";
    for (active, bench, kept) in [(PLAIN, HOLDER, true), (HOLDER, PLAIN, false)] {
        let card = trainer(CARD.0, TrainerKind::Supporter, SEARCH);
        let opponent = Side::new().active(active).bench(bench);
        let opponent = opponent.deck([ITEM, FIRE, ITEM, GRASS, WATER, LEAF, FIRE, GRASS, TOOL]);
        let mut game = with([]).game(with_ability(TEXT), card, me().hand([CARD]), opponent);
        game.decision();
        let before = game.state().zones(OPPONENT).deck().to_vec();
        game.play(CARD);
        if !kept {
            assert_eq!(offered(&mut game), [ITEM]);
            answer(&mut game, &[ITEM]);
        }
        main_phase(&mut game);
        assert_eq!(discard(&game, YOU), [CARD]);
        assert_eq!(discard(&game, OPPONENT).len(), usize::from(!kept));
        assert_eq!(game.state().zones(OPPONENT).deck() == before, kept);
        let view = game.state().observe(YOU);
        assert!(!kept || view.player(OPPONENT).deck().known().is_empty());
    }
}

#[effect_test(
    "のぞむなら、自分の手札から基本エネルギーを2枚まで選び、ベンチポケモンに好きなようにつける。その後、つけたポケモンのHPをすべて回復する。"
)]
fn the_pokemon_given_energies_recover() {
    const TEXT: &str = "のぞむなら、自分の手札から基本エネルギーを2枚まで選び、ベンチポケモンに好きなようにつける。その後、つけたポケモンのHPをすべて回復する。";
    let you = me().hand([FIRE, GRASS]).bench(pokemon(PLAIN).counters(3));
    let game = with([]).attack(NONE, TEXT, you, plain(), &[FIRE, GRASS]);
    assert_eq!(attached(&game, YOU), [0, 2]);
    assert_eq!(on_bench(&game, YOU), [0]);
}

#[effect_test(
    "のぞむなら、自分の手札から「なぞの化石」を1枚選び、トラッシュする。その場合、120ダメージ追加。"
)]
fn a_fossil_from_the_hand_adds_damage() {
    const TEXT: &str = "のぞむなら、自分の手札から「なぞの化石」を1枚選び、トラッシュする。その場合、120ダメージ追加。";
    for (picks, damage) in [(&[FIRST][..], 13), (&[], 1)] {
        let more = with([named_trainer(FIRST, TrainerKind::Item, "なぞの化石")]);
        let you = me().hand([FIRST, ITEM]);
        let game = more.attack(plus(10), TEXT, you, plain(), picks);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(discard(&game, YOU), picks);
    }
}

#[effect_test(
    "自分の手札から基本エネルギーを好きなだけ相手に見せて、見せた基本エネルギーのタイプの数×30ダメージ追加。"
)]
fn shown_energy_types_add_damage() {
    const TEXT: &str = "自分の手札から基本エネルギーを好きなだけ相手に見せて、見せた基本エネルギーのタイプの数×30ダメージ追加。";
    let you = me().hand([FIRE, FIRE, GRASS, WATER]);
    let game = with([]).attack(plus(10), TEXT, you, plain(), &[FIRE, FIRE, GRASS]);
    assert_eq!(counters(&game, OPPONENT), 7);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 4);
}

#[effect_test("自分の手札から水エネルギーを1枚選び、トラッシュする。その後、自分の山札を3枚引く。")]
fn a_water_energy_is_discarded_to_draw() {
    const TEXT: &str =
        "自分の手札から水エネルギーを1枚選び、トラッシュする。その後、自分の山札を3枚引く。";
    for (energy, picks, cards) in [
        (WATER, &[WATER][..], vec![LEAF; 3]),
        (FIRE, &[], vec![FIRE]),
    ] {
        let you = deck(&[LEAF; 4]).hand([energy]);
        let game = with([]).attack(NONE, TEXT, you, plain(), picks);
        assert_eq!(hand(&game, YOU), cards);
    }
}

#[effect_test("自分の手札をすべてトラッシュし、トラッシュした枚数が5枚以上なら、150ダメージ追加。")]
fn a_large_hand_adds_damage() {
    const TEXT: &str =
        "自分の手札をすべてトラッシュし、トラッシュした枚数が5枚以上なら、150ダメージ追加。";
    for (cards, damage) in [(4, 6), (5, 21)] {
        let you = me().hand(vec![FIRE; cards]);
        let game = with([]).attack(plus(60), TEXT, you, plain(), &[]);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(discard(&game, YOU).len(), cards);
    }
}

/// 公式 Q&A のムウマージ「ふきつなことだま」：3 枚以下でも手札は見る。
#[effect_test(
    "相手の手札を見る。相手の手札が4枚以上あるなら、その枚数が3枚になるまでカードを選び、選んだカードを相手の山札にもどして切る。"
)]
fn the_opponents_hand_is_cut_to_three() {
    const TEXT: &str = "相手の手札を見る。相手の手札が4枚以上あるなら、その枚数が3枚になるまでカードを選び、選んだカードを相手の山札にもどして切る。";
    let opponent = plain().hand([FIRE, GRASS, LEAF, EX, WATER]);
    let game = with([]).attack(NONE, TEXT, me(), opponent, &[LEAF, EX]);
    assert_eq!(deck_size(&game, OPPONENT), 7);
    let game = with([]).attack(NONE, TEXT, me(), plain().hand([LEAF; 3]), &[]);
    assert_eq!(deck_size(&game, OPPONENT), 5);
    let seen = game.state().observe(YOU);
    assert_eq!(seen.player(OPPONENT).hand().known().len(), 3);
}

#[effect_test(
    "コインを2回投げる。オモテが出たなら、相手の手札を見て、その中からカードをオモテの数ぶん選び、選んだカードを好きな順番に入れ替えて、相手の山札の下にもどす。"
)]
fn heads_put_cards_under_the_opponents_deck() {
    const TEXT: &str = "コインを2回投げる。オモテが出たなら、相手の手札を見て、その中からカードをオモテの数ぶん選び、選んだカードを好きな順番に入れ替えて、相手の山札の下にもどす。";
    let opponent = plain().hand([GRASS, LEAF, EX]);
    let game = flips([Heads, Heads]).attack(NONE, TEXT, me(), opponent, &[LEAF, GRASS]);
    let deck = from_top(&game, OPPONENT);
    assert_eq!(sorted(deck[5..].to_vec()), [GRASS, LEAF]);
}

#[effect_test(
    "コインを3回投げる。オモテが出たなら、相手の手札を見て、その中からトレーナーズをオモテの数ぶん選び、トラッシュする。"
)]
fn heads_discard_trainers_from_the_hand() {
    const TEXT: &str = "コインを3回投げる。オモテが出たなら、相手の手札を見て、その中からトレーナーズをオモテの数ぶん選び、トラッシュする。";
    let opponent = plain().hand([ITEM, SUPPORTER, FIRE, TOOL]);
    let game = flips([Heads, Tails, Heads]).attack(NONE, TEXT, me(), opponent, &[ITEM, TOOL]);
    assert_eq!(discard(&game, OPPONENT), [TOOL, ITEM]);
}

#[effect_test(
    "のぞむなら、相手に相手自身の手札をすべて山札にもどして切らせる。その場合、相手は山札を4枚引く。"
)]
fn the_opponent_may_be_made_to_redraw() {
    const TEXT: &str = "のぞむなら、相手に相手自身の手札をすべて山札にもどして切らせる。その場合、相手は山札を4枚引く。";
    for (redraw, cards) in [(true, 5), (false, 3)] {
        let opponent = plain().hand([LEAF; 2]);
        let mut game = with([]).attack(NONE, TEXT, me(), opponent, &[]);
        if redraw {
            game.yes()
        } else {
            game.no()
        }
        game.decision();
        assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), cards);
    }
}

#[effect_test(
    "自分の場のポケモンについているエネルギーの数が、相手の場のポケモンについているエネルギーの数と同じになるまで、自分のトラッシュから超エネルギーを選び、自分のポケモンに好きなようにつける。"
)]
fn energies_come_back_up_to_the_opponents_number() {
    const TEXT: &str = "自分の場のポケモンについているエネルギーの数が、相手の場のポケモンについているエネルギーの数と同じになるまで、自分のトラッシュから超エネルギーを選び、自分のポケモンに好きなようにつける。";
    let you = Side::new().active(pokemon(HOLDER).energies([FIRE]));
    let you = you.discard([PSYCHIC, FIRE, PSYCHIC, PSYCHIC]);
    let opponent = Side::new().active(pokemon(PLAIN).energies([FIRE; 3]));
    let game = with([]).attack(NONE, TEXT, you, opponent, &[]);
    assert_eq!(attached(&game, YOU), [3]);
    assert_eq!(discard(&game, YOU), [FIRE, PSYCHIC]);
}

#[effect_test(
    "相手のトラッシュからたねポケモンの「ポケモンV」を1枚選び、相手のベンチに出す。その後、そのポケモンの残りHPが「30」になるように、ダメカンをのせる。"
)]
fn a_pokemon_v_comes_back_almost_knocked_out() {
    const TEXT: &str = "相手のトラッシュからたねポケモンの「ポケモンV」を1枚選び、相手のベンチに出す。その後、そのポケモンの残りHPが「30」になるように、ダメカンをのせる。";
    let opponent = plain().discard([FIRST, EX]);
    let game = with([v(FIRST, "ためすV")]).attack(NONE, TEXT, me(), opponent, &[FIRST]);
    assert_eq!(bench_ids(&game, OPPONENT), [FIRST]);
    assert_eq!(on_bench(&game, OPPONENT), [27]);
}

#[effect_test("相手のトラッシュにあるサポートを1枚選び、その効果を、このワザの効果として使う。")]
fn a_discarded_supporter_is_used_as_the_attack() {
    const TEXT: &str =
        "相手のトラッシュにあるサポートを1枚選び、その効果を、このワザの効果として使う。";
    let opponent = plain().discard([FIRST]);
    let game = with([drawer(FIRST)]).attack(NONE, TEXT, deck(&[LEAF; 4]), opponent, &[FIRST]);
    assert_eq!(hand(&game, YOU), [LEAF; 3]);
    assert_eq!(discard(&game, OPPONENT), [FIRST]);
}

#[effect_test(
    "自分のトラッシュから「なぞの化石」と「めずらしい化石」を合計4枚まで選び、相手に見せて、山札にもどして切る。"
)]
fn two_kinds_of_fossils_return_to_the_deck() {
    const TEXT: &str = "自分のトラッシュから「なぞの化石」と「めずらしい化石」を合計4枚まで選び、相手に見せて、山札にもどして切る。";
    let more = [(FIRST, "なぞの化石"), (SECOND, "めずらしい化石")];
    let more = more.map(|(id, name)| named_trainer(id, TrainerKind::Item, name));
    let you = me().discard([FIRST, SECOND, ITEM, FIRST]);
    let game = with(more).attack(NONE, TEXT, you, plain(), &[FIRST, SECOND, FIRST]);
    assert_eq!(discard(&game, YOU), [ITEM]);
    assert_eq!(deck_size(&game, YOU), 3);
}

#[effect_test(
    "自分のトラッシュにある「ポケモンのどうぐ」をすべて相手に見せて、その枚数×30ダメージ。その後、見せた「ポケモンのどうぐ」を山札にもどして切る。"
)]
fn discarded_tools_add_up_and_go_back() {
    const TEXT: &str = "自分のトラッシュにある「ポケモンのどうぐ」をすべて相手に見せて、その枚数×30ダメージ。その後、見せた「ポケモンのどうぐ」を山札にもどして切る。";
    let you = me().discard([TOOL, ITEM, TOOL]);
    let game = with([]).attack(per(30), TEXT, you, plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 6);
    assert_eq!(discard(&game, YOU), [ITEM]);
    assert_eq!(game.ids(YOU, Zone::Deck), [TOOL, TOOL]);
}

#[effect_test("自分または相手のトラッシュからたねポケモンを1枚選び、持ち主のベンチに出す。")]
fn a_basic_pokemon_comes_back_on_either_side() {
    const TEXT: &str =
        "自分または相手のトラッシュからたねポケモンを1枚選び、持ち主のベンチに出す。";
    let game = with([]).attack(NONE, TEXT, me().discard([LEAF]), plain(), &[LEAF]);
    assert_eq!(bench_ids(&game, YOU), [LEAF]);
    let (you, opponent) = (me().discard([LEAF]), plain().discard([EX]));
    let mut game = with([]).attack(NONE, TEXT, you, opponent, &[]);
    game.choose_option(1);
    answer(&mut game, &[EX]);
    assert_eq!(bench_ids(&game, OPPONENT), [EX]);
}

#[effect_test(
    "コインを3回投げ、オモテの数×60ダメージ。すべてオモテなら、次の相手の番、このポケモンはワザのダメージや効果を受けない。"
)]
fn three_heads_protect_the_pokemon() {
    const TEXT: &str = "コインを3回投げ、オモテの数×60ダメージ。すべてオモテなら、次の相手の番、このポケモンはワザのダメージや効果を受けない。";
    for (last, damage, taken) in [(Heads, 18, 0), (Tails, 12, 10)] {
        let table = flips([Heads, Heads, last]);
        let mut game = table.attack(per(60), TEXT, deck(&[FIRE]), plain(), &[]);
        assert_eq!(counters(&game, OPPONENT), damage);
        struck(&mut game);
        assert_eq!(counters(&game, YOU), taken);
    }
}

#[effect_test("コインを2回投げ、1回でもウラなら、このワザは失敗。")]
fn one_tail_makes_the_attack_fail() {
    const TEXT: &str = "コインを2回投げ、1回でもウラなら、このワザは失敗。";
    for (coins, damage) in [([Heads, Heads], 10), ([Tails, Heads], 0)] {
        let game = flips(coins).attack(Some((100, None)), TEXT, me(), plain(), &[]);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "コインを1回投げオモテなら、次の相手の番、このポケモンがきぜつしても、相手はサイドをとれない。"
)]
fn no_prizes_are_taken_after_heads() {
    const TEXT: &str = "コインを1回投げオモテなら、次の相手の番、このポケモンがきぜつしても、相手はサイドをとれない。";
    for (coin, left) in [(Heads, 6), (Tails, 5)] {
        let you = Side::new()
            .active(pokemon(HOLDER).counters(15))
            .bench(PLAIN);
        let you = you.deck([FIRE; 2]);
        let mut game = flips([coin]).attack(NONE, TEXT, you, plain(), &[]);
        struck(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(active_id(&game, YOU), PLAIN);
        assert_eq!(prizes(&game, OPPONENT), left);
    }
}

#[effect_test(
    "コインを1回投げオモテなら、特殊状態の中から1つを選び、相手のバトルポケモンをその状態にする。"
)]
fn heads_choose_one_condition() {
    const TEXT: &str = "コインを1回投げオモテなら、特殊状態の中から1つを選び、相手のバトルポケモンをその状態にする。";
    let mut game = flips([Heads]).attack(NONE, TEXT, me(), plain(), &[]);
    game.choose_option(1);
    game.decision();
    assert!(is(&game, OPPONENT, SpecialCondition::Paralyzed));
    // 公式 Q&A のモルフォン「ミラクルパウダー」：もう受けている特殊状態は選べない。
    let foe = Side::new().active(pokemon(PLAIN).condition(SpecialCondition::Paralyzed));
    let mut game = flips([Heads]).attack(NONE, TEXT, me(), foe, &[]);
    assert_eq!(game.decision().choices().len(), 4);
}

#[effect_test(
    "コインを1回投げオモテなら、相手のバトルポケモンと、ついているすべてのカードを、すべてウラにして切り、相手の山札の下にもどす。"
)]
fn heads_put_the_active_pokemon_under_the_deck() {
    const TEXT: &str = "コインを1回投げオモテなら、相手のバトルポケモンと、ついているすべてのカードを、すべてウラにして切り、相手の山札の下にもどす。";
    let opponent = Side::new()
        .active(pokemon(EX).energies([GRASS]))
        .bench(LEAF);
    let mut game = flips([Heads]).attack(NONE, TEXT, me(), opponent, &[]);
    finish_knock_outs(&mut game);
    assert_eq!(active_id(&game, OPPONENT), LEAF);
    let deck = from_top(&game, OPPONENT);
    assert_eq!(
        (deck.len(), sorted(deck[5..].to_vec())),
        (7, vec![EX, GRASS])
    );
}

#[effect_test(
    "［相手］についている「エネルギー」の数ぶんコインを投げる。1枚でも「おもて」なら、「どく・ねむり・こんらん」の中から1つを選び、相手をその状態にする。"
)]
fn a_coin_is_flipped_for_each_energy_of_the_opponent() {
    const TEXT: &str = "［相手］についている「エネルギー」の数ぶんコインを投げる。1枚でも「おもて」なら、「どく・ねむり・こんらん」の中から1つを選び、相手をその状態にする。";
    let opponent = Side::new().active(pokemon(PLAIN).energies([FIRE, FIRE]));
    let mut game = flips([Tails, Heads]).attack(NONE, TEXT, me(), opponent, &[]);
    game.choose_option(2);
    game.decision();
    assert!(is(&game, OPPONENT, SpecialCondition::Confused));

    // すでに受けている特殊状態は選べない（公式 Q&A のモルフォン「ミラクルパウダー」と同じ）。
    let active = pokemon(PLAIN).energies([FIRE]);
    let opponent = Side::new().active(active.condition(SpecialCondition::Asleep));
    let mut game = flips([Heads]).attack(NONE, TEXT, me(), opponent, &[]);
    assert_eq!(game.decision().choices().len(), 2);
}

#[effect_test(
    "このポケモンについている基本エネルギーをすべてトラッシュし、トラッシュした基本エネルギーのタイプの数×80ダメージ。"
)]
fn types_of_discarded_energies_add_up() {
    const TEXT: &str = "このポケモンについている基本エネルギーをすべてトラッシュし、トラッシュした基本エネルギーのタイプの数×80ダメージ。";
    let you = Side::new().active(pokemon(HOLDER).energies([FIRE, FIRE, GRASS, SPECIAL]));
    let game = with([]).attack(per(80), TEXT, you, plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 16);
    assert_eq!(discard(&game, YOU), [FIRE, FIRE, GRASS]);
}

#[effect_test(
    "このポケモンについている水エネルギーを好きなだけトラッシュし、その枚数ぶん、相手のポケモンを選ぶ（1匹を2回以上選べる）。その後、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×30ダメージ。"
)]
fn a_pokemon_may_be_hit_twice() {
    const TEXT: &str = "このポケモンについている水エネルギーを好きなだけトラッシュし、その枚数ぶん、相手のポケモンを選ぶ（1匹を2回以上選べる）。その後、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×30ダメージ。";
    let you = Side::new().active(pokemon(HOLDER).energies([WATER, FIRE, WATER, WATER]));
    let picks = [WATER, WATER, WATER, EX, EX, PLAIN];
    let game = with([]).attack(NONE, TEXT, you, plain().bench(EX), &picks);
    assert_eq!(counters(&game, OPPONENT), 3);
    assert_eq!(on_bench(&game, OPPONENT), [6]);
}

#[effect_test(
    "このワザを使うためのエネルギーより、1個多く闘エネルギーがついているなら、70ダメージ追加。"
)]
fn an_energy_more_than_the_cost_adds_damage() {
    const TEXT: &str =
        "このワザを使うためのエネルギーより、1個多く闘エネルギーがついているなら、70ダメージ追加。";
    for (energies, damage) in [(1, 5), (2, 12)] {
        let mut user = with_text(plus(50), TEXT);
        user.attacks[0].cost = vec![EnergyType::Fighting];
        let active = pokemon(HOLDER).energies(vec![FIGHTING; energies]);
        let mut game = holder_game(user, active, Side::new(), plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、120ダメージ追加。"
)]
fn a_tool_is_discarded_before_the_damage() {
    const TEXT: &str = "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、120ダメージ追加。";
    for (tools, damage) in [(vec![TOOL], 13), (vec![], 1)] {
        let opponent = Side::new().active(pokemon(PLAIN).tools(tools.clone()));
        let game = with([]).attack(plus(10), TEXT, me(), opponent, &[]);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(discard(&game, OPPONENT), tools);
    }
}

#[effect_test("自分の場のポケモンについている「フュージョンエネルギー」の数×70ダメージ。")]
fn fusion_energies_on_the_field_add_up() {
    const TEXT: &str = "自分の場のポケモンについている「フュージョンエネルギー」の数×70ダメージ。";
    let you = Side::new().active(pokemon(HOLDER).energies([FIRST, FIRE]));
    let you = you.bench(pokemon(PLAIN).energies([FIRST]));
    let more = with([special(FIRST, "フュージョンエネルギー", NOT_TESTED)]);
    let game = more.attack(per(70), TEXT, you, plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 14);
}

#[effect_test(
    "相手のポケモン1匹に、自分の場のポケモンについている「フュージョンエネルギー」の数×40ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn fusion_energies_hit_any_pokemon() {
    const TEXT: &str = "相手のポケモン1匹に、自分の場のポケモンについている「フュージョンエネルギー」の数×40ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let you = Side::new().active(pokemon(HOLDER).energies([FIRST, FIRE]));
    let you = you.bench(pokemon(PLAIN).energies([FIRST]));
    let more = with([special(FIRST, "フュージョンエネルギー", NOT_TESTED)]);
    let game = more.attack(NONE, TEXT, you, plain().bench(EX), &[EX]);
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(on_bench(&game, OPPONENT), [8]);
}

#[effect_test(
    "自分の場のポケモンについている水エネルギーを好きなだけ山札にもどし、その枚数×40ダメージ。その場合、山札を切る。"
)]
fn water_energies_return_for_damage() {
    const TEXT: &str = "自分の場のポケモンについている水エネルギーを好きなだけ山札にもどし、その枚数×40ダメージ。その場合、山札を切る。";
    let you = Side::new().active(pokemon(HOLDER).energies([WATER, FIRE, WATER]));
    let you = you.bench(pokemon(PLAIN).energies([WATER]));
    let game = with([]).attack(per(40), TEXT, you, plain(), &[WATER, WATER, WATER]);
    assert_eq!(counters(&game, OPPONENT), 12);
    assert_eq!(game.ids(YOU, Zone::Deck), [WATER; 3]);
}

#[effect_test(
    "場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、次の相手の番、このポケモンはワザのダメージや効果を受けない。"
)]
fn discarding_a_stadium_protects_the_pokemon() {
    const TEXT: &str = "場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、次の相手の番、このポケモンはワザのダメージや効果を受けない。";
    for (opponent, taken) in [(plain().stadium(FIELD), 0), (plain(), 10)] {
        let mut game = with([]).attack(NONE, TEXT, deck(&[FIRE]), opponent, &[]);
        struck(&mut game);
        assert_eq!(counters(&game, YOU), taken);
    }
}

#[effect_test(
    "場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、相手のバトルポケモンについているエネルギーを2個選び、トラッシュする。"
)]
fn discarding_a_stadium_discards_energies() {
    const TEXT: &str = "場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、相手のバトルポケモンについているエネルギーを2個選び、トラッシュする。";
    let active = || Side::new().active(pokemon(PLAIN).energies([FIRE, GRASS, WATER]));
    let opponent = active().stadium(FIELD);
    let game = with([]).attack(NONE, TEXT, me(), opponent, &[FIRE, GRASS]);
    assert_eq!(discard(&game, OPPONENT), [FIRE, GRASS, FIELD]);
    let game = with([]).attack(NONE, TEXT, me(), active(), &[]);
    assert!(discard(&game, OPPONENT).is_empty());
}

/// 公式 Q&A のソーナンスV「ふんばりがえし」：相手が効果を受けないなら、のせる分だけがなくなる。
#[effect_test("おたがいのバトルポケモンにのっているダメカンを、すべてのせ替える。")]
fn the_active_pokemon_exchange_their_counters() {
    const TEXT: &str = "おたがいのバトルポケモンにのっているダメカンを、すべてのせ替える。";
    for (id, moved) in [(PLAIN, (5, 3)), (HIDER, (0, 5))] {
        let you = Side::new().active(pokemon(HOLDER).counters(3));
        let opponent = Side::new().active(pokemon(id).counters(5));
        let game = with([]).attack(NONE, TEXT, you, opponent, &[]);
        assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), moved);
    }
}

#[effect_test(
    "自分のポケモン全員にのっているダメカンをそれぞれ2個ずつ選び、相手のポケモン1匹にのせ替える。"
)]
fn counters_of_all_pokemon_gather_on_one() {
    const TEXT: &str = "自分のポケモン全員にのっているダメカンをそれぞれ2個ずつ選び、相手のポケモン1匹にのせ替える。";
    let you = Side::new().active(pokemon(HOLDER).counters(3));
    let you = you
        .bench(pokemon(PLAIN).counters(1))
        .bench(pokemon(LEAF).counters(2));
    let game = with([]).attack(NONE, TEXT, you, plain().bench(EX), &[EX]);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (1, vec![0, 0])
    );
    assert_eq!(on_bench(&game, OPPONENT), [5]);
}

#[effect_test(
    "自分のベンチポケモンを1匹選び、選んだポケモンにのっているダメカンと同じ数のダメカンを、相手のバトルポケモンにのせる。"
)]
fn counters_are_placed_like_a_benched_pokemon() {
    const TEXT: &str = "自分のベンチポケモンを1匹選び、選んだポケモンにのっているダメカンと同じ数のダメカンを、相手のバトルポケモンにのせる。";
    let you = me().bench(pokemon(PLAIN).counters(4)).bench(LEAF);
    let game = with([]).attack(NONE, TEXT, you, plain(), &[PLAIN]);
    assert_eq!(counters(&game, OPPONENT), 4);
    assert_eq!(on_bench(&game, YOU), [4, 0]);
}

#[effect_test("自分のベンチポケモン全員にのっているダメカンの数×10ダメージ。")]
fn counters_on_the_bench_add_up() {
    const TEXT: &str = "自分のベンチポケモン全員にのっているダメカンの数×10ダメージ。";
    let you = Side::new().active(pokemon(HOLDER).counters(2));
    let you = you
        .bench(pokemon(PLAIN).counters(4))
        .bench(pokemon(LEAF).counters(3));
    let game = with([]).attack(per(10), TEXT, you, plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 7);
}

#[effect_test("自分のベンチの「コマタナ」全員にのっているダメカンの数×30ダメージ追加。")]
fn counters_on_named_pokemon_add_damage() {
    const TEXT: &str = "自分のベンチの「コマタナ」全員にのっているダメカンの数×30ダメージ追加。";
    let you = me()
        .bench(pokemon(FIRST).counters(2))
        .bench(pokemon(PLAIN).counters(5));
    let game = with([named_card(FIRST, "コマタナ")]).attack(plus(30), TEXT, you, plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 9);
}

#[effect_test(
    "自分のベンチポケモン全員のHPを、すべて回復する。その後、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。"
)]
fn the_bench_recovers_and_the_pokemon_returns() {
    const TEXT: &str = "自分のベンチポケモン全員のHPを、すべて回復する。その後、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。";
    let you = Side::new().active(pokemon(HOLDER).energies([FIRE]));
    let you = you.bench(pokemon(PLAIN).counters(4));
    let mut game = with([]).attack(NONE, TEXT, you, plain(), &[]);
    finish_knock_outs(&mut game);
    assert_eq!((active_id(&game, YOU), counters(&game, YOU)), (PLAIN, 0));
    assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [HOLDER, FIRE]);
}

#[effect_test(
    "相手のバトルポケモンをどくとこんらんにする。このどくでのせるダメカンの数は8個になる。"
)]
fn strong_poison_and_confusion() {
    const TEXT: &str =
        "相手のバトルポケモンをどくとこんらんにする。このどくでのせるダメカンの数は8個になる。";
    let game = with([]).attack(NONE, TEXT, me(), plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 8);
    assert!(is(&game, OPPONENT, SpecialCondition::Confused));
}

#[effect_test(
    "相手のバトルポケモンをどくにする。この番、このポケモンが「クズモー」から進化していたなら、このどくでのせるダメカンの数は8個になる。"
)]
fn the_poison_is_stronger_just_after_evolving() {
    const TEXT: &str = "相手のバトルポケモンをどくにする。この番、このポケモンが「クズモー」から進化していたなら、このどくでのせるダメカンの数は8個になる。";
    for (evolves, poison) in [(true, 8), (false, 1)] {
        let mut user = with_text(NONE, TEXT);
        user.stage = Stage::Stage1;
        user.evolves_from = Some("クズモー".to_owned());
        let active = if evolves { FIRST } else { HOLDER };
        let you = Side::new().active(active).hand([HOLDER]);
        let more = with([named_card(FIRST, "クズモー")]);
        let mut game = more.game(user, no_card(), you, plain());
        if evolves {
            evolve(&mut game, HOLDER);
        }
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), poison);
    }
}

#[effect_test("相手のバトルポケモンをどくにする。コインを1回投げオモテなら、さらにマヒにする。")]
fn heads_paralyze_as_well() {
    const TEXT: &str =
        "相手のバトルポケモンをどくにする。コインを1回投げオモテなら、さらにマヒにする。";
    for coin in [Heads, Tails] {
        let game = flips([coin]).attack(NONE, TEXT, me(), plain(), &[]);
        assert_eq!(counters(&game, OPPONENT), 1);
        assert_eq!(
            is(&game, OPPONENT, SpecialCondition::Paralyzed),
            coin == Heads
        );
    }
}

#[effect_test(
    "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、そのポケモンをねむりにする。"
)]
fn attaching_an_energy_puts_the_pokemon_to_sleep() {
    const TEXT: &str = "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、そのポケモンをねむりにする。";
    let opponent = plain().bench(LEAF).hand([GRASS]);
    let mut game = with([]).attack(NONE, TEXT, me(), opponent, &[]);
    let active = game.active(OPPONENT).card();
    attach(&mut game, OPPONENT, GRASS, active);
    assert!(is(&game, OPPONENT, SpecialCondition::Asleep));
}

#[effect_test(
    "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、そのポケモンにダメカンを6個のせる。"
)]
fn attaching_an_energy_places_counters() {
    const TEXT: &str = "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、そのポケモンにダメカンを6個のせる。";
    for (benched, placed) in [(false, 6), (true, 0)] {
        let opponent = plain().bench(LEAF).hand([GRASS]);
        let mut game = with([]).attack(NONE, TEXT, me(), opponent, &[]);
        let active = game.active(OPPONENT).card();
        let bench = game.bench(OPPONENT, 0).card();
        attach(
            &mut game,
            OPPONENT,
            GRASS,
            if benched { bench } else { active },
        );
        assert_eq!(counters(&game, OPPONENT), placed);
    }
}

#[effect_test(
    "次の自分の番、このワザを受けたポケモンは、「れんげき」のポケモンからワザのダメージを受けたらきぜつする。"
)]
fn rapid_strike_damage_knocks_the_target_out() {
    const TEXT: &str = "次の自分の番、このワザを受けたポケモンは、「れんげき」のポケモンからワザのダメージを受けたらきぜつする。";
    for (tags, left) in [(vec![CardTag::RapidStrike], 5), (vec![], 6)] {
        let user = tagged(with_text(Some((10, None)), TEXT), tags);
        let opponent = plain().bench(LEAF);
        let mut game = with([]).game(user, no_card(), deck(&[FIRE; 3]), opponent);
        hit(&mut game);
        game.end_turn();
        hit(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(prizes(&game, YOU), left);
    }
}

#[effect_test(
    "次の相手の番、このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。"
)]
fn a_pokemon_with_full_hp_survives() {
    const TEXT: &str = "次の相手の番、このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。";
    for (before, left) in [(0, 6), (1, 5)] {
        let mut user = with_text(NONE, TEXT);
        user.hp = Hp(100);
        let active = pokemon(HOLDER).counters(before);
        let you = Side::new().bench(PLAIN).deck([FIRE; 2]);
        let mut game = holder_game(user, active, you, plain());
        hit(&mut game);
        struck(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(prizes(&game, OPPONENT), left);
        if before == 0 {
            assert_eq!(counters(&game, YOU), 9);
        }
    }
}

#[effect_test(
    "このワザは、相手のサイドの残り枚数が1枚のときにしか使えない。自分のサイドを2枚とる。"
)]
fn two_prizes_are_taken_at_the_end() {
    const TEXT: &str =
        "このワザは、相手のサイドの残り枚数が1枚のときにしか使えない。自分のサイドを2枚とる。";
    for (theirs, usable) in [(1, true), (2, false)] {
        let opponent = plain().prizes(vec![FIRE; theirs]).deck([FIRE; 2]);
        let scene = place(Vec::new(), with_text(NONE, TEXT), no_card(), me(), plain());
        let mut game = scene.opponent(opponent).build();
        assert_eq!(game.offered_attacks().is_empty(), !usable);
        if usable {
            game.use_attack(0);
            finish_knock_outs(&mut game);
            assert_eq!(prizes(&game, YOU), 4);
        }
    }
}

#[effect_test(
    "このワザは、自分のトラッシュにサポートが1枚もないときにしか使えない。相手のポケモン1匹に、100ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn no_supporter_may_be_in_the_discard_pile() {
    const TEXT: &str = "このワザは、自分のトラッシュにサポートが1枚もないときにしか使えない。相手のポケモン1匹に、100ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let you = |id| me().discard([id]);
    let game = with([]).attack(NONE, TEXT, you(ITEM), plain().bench(EX), &[EX]);
    assert_eq!(on_bench(&game, OPPONENT), [10]);
    let mut game = with([]).game(with_text(NONE, TEXT), no_card(), you(SUPPORTER), plain());
    assert!(game.offered_attacks().is_empty());
}

#[effect_test(
    "相手のポケモン1匹に、30ダメージ。このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを2枚多くとる。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_knock_out_takes_two_more_prizes() {
    const TEXT: &str = "相手のポケモン1匹に、30ダメージ。このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを2枚多くとる。［ベンチは弱点・抵抗力を計算しない。］";
    let opponent = plain().bench(pokemon(LEAF).counters(3));
    let mut game = with([]).attack(NONE, TEXT, me(), opponent, &[LEAF]);
    finish_knock_outs(&mut game);
    assert_eq!(prizes(&game, YOU), 3);
}

#[effect_test(
    "相手のポケモン1匹に、60ダメージ。このワザのダメージは、ベンチでも弱点・抵抗力を計算する。"
)]
fn weakness_counts_on_the_bench() {
    const TEXT: &str =
        "相手のポケモン1匹に、60ダメージ。このワザのダメージは、ベンチでも弱点・抵抗力を計算する。";
    let weak = CardData::Pokemon(weak_to_fire(FIRST, "よわいポケモン"));
    let game = with([weak]).attack(NONE, TEXT, me(), plain().bench(FIRST), &[FIRST]);
    assert_eq!(on_bench(&game, OPPONENT), [12]);
}

#[effect_test(
    "相手のポケモン全員に、それぞれ30ダメージ。自分の手札が1枚でもあるなら、このワザは失敗。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn everyone_is_hit_if_the_hand_is_empty() {
    const TEXT: &str = "相手のポケモン全員に、それぞれ30ダメージ。自分の手札が1枚でもあるなら、このワザは失敗。［ベンチは弱点・抵抗力を計算しない。］";
    for (cards, damage) in [(vec![], 3), (vec![FIRE], 0)] {
        let game = with([]).attack(NONE, TEXT, me().hand(cards), plain().bench(EX), &[]);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(on_bench(&game, OPPONENT), [damage]);
    }
}

#[effect_test(
    "自分のベンチポケモンの数×10ダメージ追加。このワザのダメージは、弱点と、相手のバトルポケモンにかかっている効果を計算しない。"
)]
fn the_bench_adds_damage_without_weakness() {
    const TEXT: &str = "自分のベンチポケモンの数×10ダメージ追加。このワザのダメージは、弱点と、相手のバトルポケモンにかかっている効果を計算しない。";
    let weak = CardData::Pokemon(weak_to_fire(FIRST, "よわいポケモン"));
    let you = me().bench(LEAF).bench(PLAIN);
    let opponent = Side::new().active(FIRST);
    let game = with([weak]).attack(plus(10), TEXT, you, opponent, &[]);
    assert_eq!(counters(&game, OPPONENT), 3);
}

#[effect_test(
    "自分のベンチに「コバルオン」「テラキオン」「ケルディオ」がいるなら、70ダメージ追加。"
)]
fn three_named_pokemon_on_the_bench_add_damage() {
    const TEXT: &str =
        "自分のベンチに「コバルオン」「テラキオン」「ケルディオ」がいるなら、70ダメージ追加。";
    let more = [
        (FIRST, "コバルオン"),
        (SECOND, "テラキオン"),
        (THIRD, "ケルディオ"),
    ];
    let more = more.map(|(id, name)| named_card(id, name));
    for (last, damage) in [(THIRD, 8), (PLAIN, 1)] {
        let you = me().bench(FIRST).bench(SECOND).bench(last);
        let game = with(more.clone()).attack(plus(10), TEXT, you, plain(), &[]);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "自分のベンチにそれぞれ、「ニョロモ」がいるなら60ダメージ追加、「ニョロゾ」がいるなら90ダメージ追加、「ニョロボン」がいるなら120ダメージ追加。"
)]
fn each_named_pokemon_adds_its_own_damage() {
    const TEXT: &str = "自分のベンチにそれぞれ、「ニョロモ」がいるなら60ダメージ追加、「ニョロゾ」がいるなら90ダメージ追加、「ニョロボン」がいるなら120ダメージ追加。";
    let more = [
        (FIRST, "ニョロモ"),
        (SECOND, "ニョロゾ"),
        (THIRD, "ニョロボン"),
    ];
    let more = more.map(|(id, name)| named_card(id, name));
    let you = me().bench(FIRST).bench(THIRD).bench(FIRST);
    let game = with(more).attack(plus(10), TEXT, you, plain(), &[]);
    assert_eq!(counters(&game, OPPONENT), 19);
}

#[effect_test("自分のベンチの「サシカマス」を好きなだけトラッシュし、その枚数×60ダメージ。")]
fn named_benched_pokemon_are_discarded_for_damage() {
    const TEXT: &str =
        "自分のベンチの「サシカマス」を好きなだけトラッシュし、その枚数×60ダメージ。";
    let you = me().bench(FIRST).bench(PLAIN).bench(FIRST);
    let more = with([named_card(FIRST, "サシカマス")]);
    let game = more.attack(per(60), TEXT, you, plain(), &[FIRST, FIRST]);
    assert_eq!(counters(&game, OPPONENT), 12);
    assert_eq!(bench_ids(&game, YOU), [PLAIN]);
}

#[effect_test(
    "自分のベンチの「ドラメシヤ」を、相手の場のポケモンの数ぶんまでトラッシュし、トラッシュした数ぶん、相手のポケモンを選ぶ。その後、選んだポケモン全員に、弱点・抵抗力を計算せず、それぞれ100ダメージ。"
)]
fn a_pokemon_is_hit_for_each_discarded_one() {
    const TEXT: &str = "自分のベンチの「ドラメシヤ」を、相手の場のポケモンの数ぶんまでトラッシュし、トラッシュした数ぶん、相手のポケモンを選ぶ。その後、選んだポケモン全員に、弱点・抵抗力を計算せず、それぞれ100ダメージ。";
    let you = me().bench(FIRST).bench(FIRST).bench(FIRST);
    let more = with([named_card(FIRST, "ドラメシヤ")]);
    let picks = [FIRST, FIRST, PLAIN, EX];
    let game = more.attack(NONE, TEXT, you, plain().bench(EX), &picks);
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (10, vec![10])
    );
    assert_eq!(bench_ids(&game, YOU), [FIRST]);
}

#[effect_test(
    "ダメカンがのっている相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。"
)]
fn a_damaged_pokemon_goes_back_to_the_hand() {
    const TEXT: &str = "ダメカンがのっている相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。";
    for (before, active) in [(1, LEAF), (0, EX)] {
        let target = pokemon(EX).energies([GRASS]).counters(before);
        let opponent = Side::new().active(target).bench(LEAF);
        let mut game = with([]).attack(NONE, TEXT, me(), opponent, &[]);
        finish_knock_outs(&mut game);
        assert_eq!(active_id(&game, OPPONENT), active);
        let returned = hand(&game, OPPONENT) == [EX, FIRE, GRASS];
        assert_eq!(returned, before == 1);
    }
}

#[effect_test("相手の場の「かがやくポケモン」を1匹選び、きぜつさせる。")]
fn a_radiant_pokemon_is_knocked_out() {
    const TEXT: &str = "相手の場の「かがやくポケモン」を1匹選び、きぜつさせる。";
    let more = with([has_tag(
        FIRST,
        "かがやくポケモン",
        &[CardTag::Radiant, CardTag::RuleBox],
    )]);
    let mut game = more.attack(NONE, TEXT, me(), plain().bench(FIRST), &[FIRST]);
    finish_knock_outs(&mut game);
    assert!(bench_ids(&game, OPPONENT).is_empty());
    assert_eq!(prizes(&game, YOU), 5);
}

#[effect_test(
    "相手の進化しているポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。はがしたカードは、相手の山札にもどして切る。"
)]
fn evolution_cards_are_peeled_off() {
    const TEXT: &str = "相手の進化しているポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。はがしたカードは、相手の山札にもどして切る。";
    for (more, left) in [(true, PLAIN), (false, STAGE1)] {
        let you = deck(&[FIRE; 6]);
        let opponent = plain().hand([STAGE1, STAGE2]);
        let mut game = with([]).game(with_text(NONE, TEXT), no_card(), you, opponent);
        for id in [STAGE1, STAGE2] {
            game.end_turn();
            evolve(&mut game, id);
            game.end_turn();
        }
        game.use_attack(0);
        answer(&mut game, &[STAGE2]);
        if more {
            game.yes()
        } else {
            game.no()
        }
        game.decision();
        assert_eq!(active_id(&game, OPPONENT), left);
        assert_eq!(deck_size(&game, OPPONENT), if more { 5 } else { 4 });
    }
}

// --- 特性 ---

#[effect_test(
    "自分の手札からこのポケモンにエネルギーをつけるたび、このポケモンの特殊状態をすべて回復する。"
)]
fn attaching_an_energy_cures_the_pokemon() {
    const TEXT: &str = "自分の手札からこのポケモンにエネルギーをつけるたび、このポケモンの特殊状態をすべて回復する。";
    let active = pokemon(HOLDER).condition(SpecialCondition::Poisoned);
    let you = Side::new().active(active).hand([FIRE]);
    let mut game = with([]).ability(TEXT, you, plain());
    let active = game.active(YOU).card();
    attach(&mut game, YOU, FIRE, active);
    assert!(!is(&game, YOU, SpecialCondition::Poisoned));
}

/// 公式 Q&A のキングドラ「かいていのぬし」：2 匹いれば、それぞれ使える。
#[effect_test(
    "自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている水エネルギーを好きなだけ選び、このポケモンにつけ替える。"
)]
fn energies_of_a_knocked_out_pokemon_are_taken_over() {
    const TEXT: &str = "自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている水エネルギーを好きなだけ選び、このポケモンにつけ替える。";
    let active = pokemon(LEAF).energies([WATER, FIRE, WATER]);
    let you = Side::new().active(active).bench(HOLDER).bench(HOLDER);
    let mut game = with([]).ability(TEXT, you.deck([FIRE; 2]), plain());
    game.end_turn();
    game.use_attack(0);
    let first = game.decision().choices()[0];
    game.apply(first);
    pick(&mut game, WATER);
    game.done();
    answer(&mut game, &[WATER]);
    finish_knock_outs(&mut game);
    assert_eq!(attached(&game, YOU), [1, 1]);
    assert_eq!(discard(&game, YOU), [FIRE, LEAF]);
}

#[effect_test(
    "このポケモンがいるかぎり、自分のバトル場の「ブリガロンV」が、相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを3個のせる。"
)]
fn a_benched_pokemon_avenges_the_named_one() {
    const TEXT: &str = "このポケモンがいるかぎり、自分のバトル場の「ブリガロンV」が、相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを3個のせる。";
    for (active, placed) in [(FIRST, 3), (PLAIN, 0)] {
        let you = Side::new().active(active).bench(HOLDER);
        let mut game = with([v(FIRST, "ブリガロンV")]).ability(TEXT, you.deck([FIRE]), plain());
        struck(&mut game);
        assert_eq!(counters(&game, OPPONENT), placed);
    }
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを3個のせる。"
)]
fn attaching_energies_hurts_the_opponent() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを3個のせる。";
    let opponent = plain().hand([GRASS]);
    let mut game = with([]).ability(TEXT, me(), opponent);
    game.end_turn();
    let active = game.active(OPPONENT).card();
    attach(&mut game, OPPONENT, GRASS, active);
    assert_eq!(counters(&game, OPPONENT), 3);
}

#[effect_test(
    "自分の場に「レジロック」「レジアイス」「レジスチル」「レジエレキ」「レジドラゴ」がいるなら、自分の番に1回使える。自分のトラッシュからエネルギーを3枚まで選び、自分のポケモン1匹につける。"
)]
fn five_named_pokemon_bring_back_energies() {
    const TEXT: &str = "自分の場に「レジロック」「レジアイス」「レジスチル」「レジエレキ」「レジドラゴ」がいるなら、自分の番に1回使える。自分のトラッシュからエネルギーを3枚まで選び、自分のポケモン1匹につける。";
    let more = [
        (FIRST, "レジロック"),
        (SECOND, "レジアイス"),
        (THIRD, "レジスチル"),
        (FOURTH, "レジエレキ"),
        (FIFTH, "レジドラゴ"),
    ];
    let more = more.map(|(id, name)| named_card(id, name));
    let four = || me().bench(FIRST).bench(SECOND).bench(THIRD).bench(FOURTH);
    let you = four().bench(FIFTH).discard([FIRE, GRASS, WATER, FIRE]);
    let picks = [FIRE, GRASS, WATER, SECOND];
    let game = with(more.clone()).used(TEXT, you, plain(), &picks);
    assert_eq!(attached(&game, YOU), [0, 0, 3, 0, 0, 0]);
    let mut game = with(more).ability(TEXT, four().discard([FIRE]), plain());
    assert!(ability_offered(&mut game).is_none());
}

#[effect_test(
    "自分の番に1回使える。自分のトラッシュからたねポケモンの「ポケモンV」を1枚選び、このポケモンと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。このポケモンは、トラッシュする。"
)]
fn the_pokemon_is_replaced_from_the_discard_pile() {
    const TEXT: &str = "自分の番に1回使える。自分のトラッシュからたねポケモンの「ポケモンV」を1枚選び、このポケモンと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。このポケモンは、トラッシュする。";
    let active = pokemon(HOLDER).counters(3).energies([FIRE]);
    let you = Side::new().active(active).discard([PLAIN, FIRST]);
    let game = with([v(FIRST, "ためすV")]).used(TEXT, you, plain(), &[FIRST]);
    assert_eq!((active_id(&game, YOU), counters(&game, YOU)), (FIRST, 3));
    assert_eq!(attached(&game, YOU), [1]);
    assert_eq!(discard(&game, YOU), [PLAIN, HOLDER]);
}

#[effect_test(
    "自分の番に1回使える。自分のポケモンを1匹選び、コインを1回投げる。オモテなら、そのポケモンのHPを「90」回復する。ウラなら、そのポケモンにダメカンを3個のせる。"
)]
fn a_coin_heals_or_hurts() {
    const TEXT: &str = "自分の番に1回使える。自分のポケモンを1匹選び、コインを1回投げる。オモテなら、そのポケモンのHPを「90」回復する。ウラなら、そのポケモンにダメカンを3個のせる。";
    for (coin, after) in [(Heads, 1), (Tails, 13)] {
        let you = Side::new().active(pokemon(HOLDER).counters(10));
        let game = flips([coin]).used(TEXT, you, plain(), &[HOLDER]);
        assert_eq!(counters(&game, YOU), after);
    }
}

#[effect_test(
    "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見てから、相手の山札の下にもどす。"
)]
fn damage_puts_a_card_of_the_hand_under_the_deck() {
    const TEXT: &str = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見てから、相手の山札の下にもどす。";
    let mut game = with([]).ability(TEXT, deck(&[FIRE]), plain());
    struck(&mut game);
    assert!(hand(&game, OPPONENT).is_empty());
    assert_eq!(deck_size(&game, OPPONENT), 6);
}

#[effect_test(
    "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分はコインを3回投げ、オモテの数×3個のダメカンを、ワザを使ったポケモンにのせる。"
)]
fn heads_place_counters_on_the_attacker() {
    const TEXT: &str = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分はコインを3回投げ、オモテの数×3個のダメカンを、ワザを使ったポケモンにのせる。";
    let table = flips([Heads, Tails, Heads]);
    let mut game = table.ability(TEXT, deck(&[FIRE]), plain());
    struck(&mut game);
    assert_eq!(counters(&game, OPPONENT), 6);
}

#[effect_test(
    "このポケモンがいるかぎり、自分の場の、名前に「マタドガス」とつくポケモンについている基本悪エネルギーは、それぞれ悪エネルギー2個ぶんとしてはたらく。この効果は、この特性を持つポケモンが何匹いても、重ならない。"
)]
fn dark_energies_count_twice_on_named_pokemon() {
    const TEXT: &str = "このポケモンがいるかぎり、自分の場の、名前に「マタドガス」とつくポケモンについている基本悪エネルギーは、それぞれ悪エネルギー2個ぶんとしてはたらく。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    let cost = [EnergyType::Darkness; 2];
    let more = [
        costly(FIRST, "マタドガス", &cost),
        costly(SECOND, "ドガース", &cost),
    ];
    for (active, holders, usable) in [(FIRST, 1, true), (FIRST, 0, false), (SECOND, 1, false)] {
        let you = Side::new().active(pokemon(active).energies([DARK]));
        let you = (0..holders).fold(you, |side, _| side.bench(HOLDER));
        let mut game = with(more.clone()).ability(TEXT, you, plain());
        assert_eq!(game.offered_attacks().len(), usize::from(usable));
    }
}

/// 何匹いても重ならない。
#[effect_test(
    "このポケモンがいるかぎり、自分の場のポケモンについている基本炎エネルギーは、それぞれ炎エネルギー2個ぶんとしてはたらく。この効果は、この特性を持つポケモンが何匹いても、重ならない。"
)]
fn fire_energies_count_twice() {
    const TEXT: &str = "このポケモンがいるかぎり、自分の場のポケモンについている基本炎エネルギーは、それぞれ炎エネルギー2個ぶんとしてはたらく。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    for (cost, usable) in [(2, true), (3, false)] {
        let more = [costly(
            FIRST,
            "ワザが重いポケモン",
            &vec![EnergyType::Fire; cost],
        )];
        let active = pokemon(FIRST).energies([FIRE]);
        let you = Side::new().active(active).bench(HOLDER).bench(HOLDER);
        let mut game = with(more).ability(TEXT, you, plain());
        assert_eq!(game.offered_attacks().len(), usize::from(usable));
    }
}

#[effect_test(
    "このポケモンがねむりなら、相手のポケモンからワザのダメージを受けてきぜつしても、相手はサイドをとれない。"
)]
fn no_prizes_are_taken_for_a_sleeping_pokemon() {
    const TEXT: &str = "このポケモンがねむりなら、相手のポケモンからワザのダメージを受けてきぜつしても、相手はサイドをとれない。";
    for (asleep, left) in [(true, 6), (false, 5)] {
        let active = pokemon(HOLDER).counters(15);
        let active = if asleep {
            active.condition(SpecialCondition::Asleep)
        } else {
            active
        };
        let you = Side::new().active(active).bench(PLAIN).deck([FIRE; 2]);
        let mut game = flips([Tails]).ability(TEXT, you, plain());
        struck(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(prizes(&game, OPPONENT), left);
    }
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手のバトルポケモンが使うワザのダメージは、すべて「-30」される。"
)]
fn the_opponents_active_pokemon_deals_less() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、相手のバトルポケモンが使うワザのダメージは、すべて「-30」される。";
    for (you, taken) in [(me(), 7), (plain().bench(HOLDER), 10)] {
        let mut game = with([]).ability(TEXT, you.deck([FIRE]), plain());
        struck(&mut game);
        assert_eq!(counters(&game, YOU), taken);
    }
}

#[effect_test(
    "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。残りのカードは、山札の上にもどす。"
)]
fn one_of_the_top_two_cards_is_taken() {
    const TEXT: &str = "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。残りのカードは、山札の上にもどす。";
    let game = with([]).used(TEXT, deck(&[GRASS, LEAF, FIRE]), plain(), &[LEAF]);
    assert_eq!(hand(&game, YOU), [LEAF]);
    assert_eq!(from_top(&game, YOU), [GRASS, FIRE]);
    let mut game = with([]).ability(TEXT, plain().bench(HOLDER).deck([FIRE; 3]), plain());
    assert!(ability_offered(&mut game).is_none());
}

#[effect_test(
    "このポケモンがベンチにいるなら、自分の番に1回使える。このポケモンを自分のバトルポケモンと入れ替える。"
)]
fn a_benched_pokemon_comes_forward() {
    const TEXT: &str = "このポケモンがベンチにいるなら、自分の番に1回使える。このポケモンを自分のバトルポケモンと入れ替える。";
    let game = with([]).used(TEXT, plain().bench(LEAF).bench(HOLDER), plain(), &[]);
    assert_eq!(active_id(&game, YOU), HOLDER);
    assert_eq!(sorted(bench_ids(&game, YOU)), [PLAIN, LEAF]);
    let mut game = with([]).ability(TEXT, me().bench(LEAF), plain());
    assert!(ability_offered(&mut game).is_none());
}

#[effect_test(
    "このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。"
)]
fn a_pokemon_always_survives_with_full_hp() {
    const TEXT: &str = "このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。";
    for (before, left) in [(0, 6), (1, 5)] {
        let mut sturdy = with_ability(TEXT);
        sturdy.hp = Hp(100);
        let active = pokemon(HOLDER).counters(before);
        let you = Side::new().bench(PLAIN).deck([FIRE; 2]);
        let mut game = holder_game(sturdy, active, you, plain());
        struck(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(prizes(&game, OPPONENT), left);
    }
}

#[effect_test(
    "このポケモンは、ワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のポケモンがバトル場に出たあと、2回目のワザを使う。）"
)]
fn the_pokemon_attacks_twice() {
    const TEXT: &str = "このポケモンは、ワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のポケモンがバトル場に出たあと、2回目のワザを使う。）";
    let mut game = with([]).ability(TEXT, me(), plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 10);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 20);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

#[effect_test(
    "自分の場に「ユクシー」「アグノム」がいるなら、自分のポケモン全員の弱点は、すべてなくなる。"
)]
fn weakness_is_gone_with_both_partners() {
    const TEXT: &str = "自分の場に「ユクシー」「アグノム」がいるなら、自分のポケモン全員の弱点は、すべてなくなる。";
    let weak = CardData::Pokemon(weak_to_fire(THIRD, "よわいポケモン"));
    let more = [
        named_card(FIRST, "ユクシー"),
        named_card(SECOND, "アグノム"),
        weak,
    ];
    for (partner, damage) in [(SECOND, 10), (LEAF, 20)] {
        let opponent = Side::new().active(THIRD).bench(HOLDER).bench(FIRST);
        let mut game = with(more.clone()).ability(TEXT, plain(), opponent.bench(partner));
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "自分の手札の枚数が4枚なら、このポケモンがワザを使うためのエネルギーは、無色エネルギー3個ぶん少なくなる。"
)]
fn four_cards_in_hand_lower_the_cost() {
    const TEXT: &str = "自分の手札の枚数が4枚なら、このポケモンがワザを使うためのエネルギーは、無色エネルギー3個ぶん少なくなる。";
    for (cards, usable) in [(3, false), (4, true), (5, false)] {
        let mut user = with_ability(TEXT);
        user.attacks[0].cost = vec![EnergyType::Colorless; 3];
        let mut game = holder_game(
            user,
            HOLDER.into(),
            Side::new().hand(vec![FIRE; cards]),
            plain(),
        );
        assert_eq!(game.offered_attacks().len(), usize::from(usable));
    }
}

#[effect_test(
    "自分の番に1回使える。コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをどくとねむりにする。"
)]
fn heads_call_up_a_pokemon_with_conditions() {
    const TEXT: &str = "自分の番に1回使える。コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをどくとねむりにする。";
    let table = flips([Heads]);
    let game = table.used(TEXT, me(), plain().bench(LEAF).bench(EX), &[EX]);
    assert_eq!(active_id(&game, OPPONENT), EX);
    assert!(is(&game, OPPONENT, SpecialCondition::Poisoned));
    assert!(is(&game, OPPONENT, SpecialCondition::Asleep));
}

/// 公式 Q&A のキングドラ「さかまくかいりゅう」：手札の無いプレイヤーは選べない。
#[effect_test(
    "自分の番に1回使える。自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべてウラにして切り、山札の下にもどす。その後、選ばれたプレイヤーは山札を4枚引く。"
)]
fn either_player_renews_the_hand() {
    const TEXT: &str = "自分の番に1回使える。自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべてウラにして切り、山札の下にもどす。その後、選ばれたプレイヤーは山札を4枚引く。";
    let you = || deck(&[LEAF; 5]).hand([GRASS]);
    let opponent = plain().hand([EX, WATER]);
    let mut game = with([]).used(TEXT, you(), opponent.clone(), &[]);
    game.choose_option(1);
    main_phase(&mut game);
    assert_eq!(hand(&game, OPPONENT), [FIRE; 4]);
    assert_eq!(sorted(from_top(&game, OPPONENT)[2..].to_vec()), [EX, WATER]);
    let game = with([]).used(TEXT, you(), plain(), &[]);
    assert_eq!(hand(&game, YOU), [LEAF; 4]);
    assert_eq!(from_top(&game, YOU), [LEAF, GRASS]);
    let mut game = with([]).ability(TEXT, deck(&[LEAF; 5]), plain());
    assert!(ability_offered(&mut game).is_none());
}

#[effect_test(
    "自分の番に1回使える。超エネルギーがついている自分のバトルポケモンのHPを「20」回復し、特殊状態も1つ回復する。"
)]
fn the_active_pokemon_recovers_with_an_energy() {
    const TEXT: &str = "自分の番に1回使える。超エネルギーがついている自分のバトルポケモンのHPを「20」回復し、特殊状態も1つ回復する。";
    let active = |energy| {
        let active = pokemon(HOLDER).counters(5).energies([energy]);
        Side::new().active(active.condition(SpecialCondition::Poisoned))
    };
    let game = with([]).used(TEXT, active(PSYCHIC), plain(), &[]);
    assert_eq!(counters(&game, YOU), 3);
    assert!(!is(&game, YOU, SpecialCondition::Poisoned));
    let mut game = with([]).ability(TEXT, active(FIRE), plain());
    assert!(ability_offered(&mut game).is_none());
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のトラッシュからエネルギーを3枚まで選び、相手のポケモンに好きなようにつける。"
)]
fn the_opponents_energies_are_attached() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のトラッシュからエネルギーを3枚まで選び、相手のポケモンに好きなようにつける。";
    let opponent = plain().discard([FIRE, LEAF, GRASS, WATER, FIRE]);
    let game = with([]).evolved(TEXT, Side::new(), opponent, &[FIRE, GRASS, WATER]);
    assert_eq!(attached(&game, OPPONENT), [3]);
    assert_eq!(discard(&game, OPPONENT), [FIRE, LEAF]);
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の進化しているベンチポケモンを1匹選び、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。"
)]
fn a_benched_pokemon_is_devolved_into_the_hand() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の進化しているベンチポケモンを1匹選び、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。";
    let you = Side::new().deck([FIRE; 3]);
    let opponent = plain().bench(LEAF).hand([STAGE1]);
    let mut game = with([]).evolving(TEXT, you, opponent);
    game.end_turn();
    evolve(&mut game, STAGE1);
    retreat_freely(&mut game, LEAF);
    game.end_turn();
    evolve(&mut game, HOLDER);
    activate(&mut game);
    answer(&mut game, &[STAGE1]);
    assert_eq!(bench_ids(&game, OPPONENT), [PLAIN]);
    assert!(hand(&game, OPPONENT).contains(&STAGE1));
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分のポケモン（「アーマーガア」をのぞく）を1匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。"
)]
fn another_pokemon_returns_to_the_hand() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分のポケモン（「アーマーガア」をのぞく）を1匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。";
    let you = Side::new()
        .bench(pokemon(LEAF).energies([FIRE]))
        .bench(FIRST);
    let mut game = with([named_card(FIRST, "アーマーガア")]).evolving(TEXT, you, plain());
    evolve(&mut game, HOLDER);
    activate(&mut game);
    assert!(!offered(&mut game).contains(&FIRST));
    answer(&mut game, &[LEAF]);
    assert_eq!(hand(&game, YOU), [FIRE, LEAF]);
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手の手札からオモテを見ないで1枚選び、トラッシュする。"
)]
fn the_hand_is_discarded_on_evolving_and_on_a_knock_out() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手の手札からオモテを見ないで1枚選び、トラッシュする。";
    let game = with([]).evolved(TEXT, Side::new(), plain().hand([GRASS]), &[]);
    assert_eq!(discard(&game, OPPONENT), [GRASS]);
    let you = Side::new()
        .active(pokemon(HOLDER).counters(15))
        .bench(PLAIN);
    let mut game = with([]).ability(TEXT, you.deck([FIRE; 2]), plain());
    struck(&mut game);
    game.yes();
    finish_knock_outs(&mut game);
    assert_eq!(discard(&game, OPPONENT), [FIRE]);
}

#[effect_test(
    "自分の番に何回でも使える。自分の場のポケモンについているエネルギーを1個選び、自分の別の「れんげき」のポケモンにつけ替える。"
)]
fn energies_move_to_other_rapid_strike_pokemon() {
    const TEXT: &str = "自分の番に何回でも使える。自分の場のポケモンについているエネルギーを1個選び、自分の別の「れんげき」のポケモンにつけ替える。";
    let more = with([has_tag(
        FIRST,
        "れんげきのポケモン",
        &[CardTag::RapidStrike],
    )]);
    let you = Side::new().active(pokemon(HOLDER).energies([FIRE, GRASS]));
    let mut game = more.used(TEXT, you.bench(FIRST).bench(LEAF), plain(), &[GRASS]);
    assert_eq!(attached(&game, YOU), [1, 1, 0]);
    activate(&mut game);
    answer(&mut game, &[FIRE]);
    assert_eq!(attached(&game, YOU), [0, 2, 0]);
    // 1 匹だけの「れんげき」のポケモンにしかついていないので、つけ替えられない。
    let choices = game.decision().choices().to_vec();
    let usable = |choice: &Choice| matches!(choice, Choice::UseAbility { .. });
    assert!(!choices.iter().any(usable));
}

#[effect_test(
    "自分の番に何回でも使える。自分の手札から水エネルギーを1枚選び、自分の場にいるワザ「きままにおよぐ」を持つポケモンにつける。"
)]
fn water_energies_go_to_pokemon_with_the_attack() {
    const TEXT: &str = "自分の番に何回でも使える。自分の手札から水エネルギーを1枚選び、自分の場にいるワザ「きままにおよぐ」を持つポケモンにつける。";
    let mut swimmer = named(FIRST, "およぐポケモン", 300);
    swimmer.attacks[0].name = "きままにおよぐ".to_owned();
    let you = me().bench(FIRST).bench(LEAF).hand([WATER, WATER, FIRE]);
    let more = with([CardData::Pokemon(swimmer)]);
    let mut game = more.used(TEXT, you, plain(), &[WATER]);
    activate(&mut game);
    answer(&mut game, &[WATER]);
    assert_eq!(attached(&game, YOU), [0, 2, 0]);
    assert_eq!(hand(&game, YOU), [FIRE]);
}

// --- グッズとサポート ---

#[effect_test(
    "自分のトラッシュからたねポケモンを1枚選び、自分の場のたねポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。"
)]
fn a_basic_pokemon_is_replaced() {
    const TEXT: &str = "自分のトラッシュからたねポケモンを1枚選び、自分の場のたねポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。";
    let active = pokemon(PLAIN).counters(3).energies([FIRE]);
    let you = Side::new()
        .active(active)
        .bench(STAGE1)
        .discard([EX, STAGE1]);
    let game = with([]).played(TEXT, you, plain(), &[EX, PLAIN]);
    assert_eq!((active_id(&game, YOU), counters(&game, YOU)), (EX, 3));
    assert_eq!(attached(&game, YOU), [1, 0]);
    assert_eq!(discard(&game, YOU), [PLAIN, STAGE1, CARD]);
}

#[effect_test(
    "自分の場のポケモン1匹にのっているダメカンを2個まで選び、自分の別のポケモンに好きなようにのせ替える。"
)]
fn counters_are_spread_over_own_pokemon() {
    const TEXT: &str = "自分の場のポケモン1匹にのっているダメカンを2個まで選び、自分の別のポケモンに好きなようにのせ替える。";
    let you = || {
        Side::new()
            .active(pokemon(PLAIN).counters(3))
            .bench(LEAF)
            .bench(EX)
    };
    let mut game = with([]).played(TEXT, you(), plain(), &[PLAIN]);
    game.choose_option(1);
    answer(&mut game, &[LEAF, EX]);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (1, vec![1, 1])
    );
}

/// 公式 Q&A のスマホロトム：1 枚は必ず選ぶ。
#[effect_test(
    "自分の山札を上から5枚見て、その中からカードを1枚選ぶ。残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。"
)]
fn the_chosen_card_goes_on_top() {
    const TEXT: &str = "自分の山札を上から5枚見て、その中からカードを1枚選ぶ。残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。";
    let you = plain().deck([GRASS, LEAF, FIRE, FIRE, FIRE, EX]);
    let mut game = with([]).item(TEXT, you, plain());
    game.play(CARD);
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    let deck = from_top(&game, YOU);
    assert_eq!((deck.len(), deck[0]), (6, LEAF));
}

#[effect_test(
    "おたがいのプレイヤーは、それぞれ自分の山札を上から3枚オモテにして、その中にあるポケモンをすべて、相手に見せて、手札に加える。残りのカードは山札にもどして切る。"
)]
fn both_players_take_pokemon_from_the_top() {
    const TEXT: &str = "おたがいのプレイヤーは、それぞれ自分の山札を上から3枚オモテにして、その中にあるポケモンをすべて、相手に見せて、手札に加える。残りのカードは山札にもどして切る。";
    let you = plain().deck([LEAF, FIRE, EX, GRASS]);
    let opponent = plain().deck([PLAIN]);
    let game = with([]).played(TEXT, you, opponent, &[]);
    assert_eq!(hand(&game, YOU), [EX, LEAF]);
    assert_eq!(hand(&game, OPPONENT), [PLAIN]);
    assert_eq!((deck_size(&game, YOU), deck_size(&game, OPPONENT)), (2, 6));
}

#[effect_test(
    "コインを1回投げオモテなら、自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。ウラなら、この「ふかそうち」はトラッシュせずに、山札の下にもどす。"
)]
fn tails_put_the_card_under_the_deck() {
    const TEXT: &str = "コインを1回投げオモテなら、自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。ウラなら、この「ふかそうち」はトラッシュせずに、山札の下にもどす。";
    for (coin, used, bottom) in [(Heads, vec![CARD], FIRE), (Tails, vec![], CARD)] {
        let more = with([named_trainer(FIRST, TrainerKind::Item, "ふかそうち")]);
        let you = plain().deck([LEAF, FIRE]);
        let picks: &[CardId] = if coin == Heads { &[LEAF] } else { &[] };
        let game = more.coins([coin]).played(TEXT, you, plain(), picks);
        assert_eq!(discard(&game, YOU), used);
        assert_eq!(from_top(&game, YOU).last(), Some(&bottom));
        assert_eq!(bench_ids(&game, YOU), picks);
    }
}

#[effect_test(
    "自分のトラッシュからトレーナーズを1枚選び、相手に見せて、手札に加えて良いかを相手にたずねる。相手が良いなら、選んだカードを手札に加える。良くないなら、選んだカードをトラッシュにもどし、自分の山札を3枚引く。"
)]
fn the_opponent_decides_what_is_taken() {
    const TEXT: &str = "自分のトラッシュからトレーナーズを1枚選び、相手に見せて、手札に加えて良いかを相手にたずねる。相手が良いなら、選んだカードを手札に加える。良くないなら、選んだカードをトラッシュにもどし、自分の山札を3枚引く。";
    for (option, taken) in [(0, vec![ITEM]), (1, vec![LEAF; 3])] {
        let you = plain().discard([ITEM, SUPPORTER]).deck([LEAF; 4]);
        let mut game = with([]).played(TEXT, you, plain(), &[ITEM]);
        assert_eq!(game.decision().player(), OPPONENT);
        game.choose_option(option);
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU), taken);
    }
}

#[effect_test(
    "自分のバトルポケモンをベンチポケモンと入れ替える。 追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。その場合、ベンチに入れ替えたポケモンのHPを「120」回復する。"
)]
fn discarding_cards_heals_the_benched_pokemon() {
    const TEXT: &str = "自分のバトルポケモンをベンチポケモンと入れ替える。 追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。その場合、ベンチに入れ替えたポケモンのHPを「120」回復する。";
    for (pays, left, discarded) in [(true, 1, 3), (false, 13, 1)] {
        let you = Side::new().active(pokemon(PLAIN).counters(13)).bench(LEAF);
        let mut game = with([]).played(TEXT, you.hand([FIRE, GRASS]), plain(), &[]);
        if pays {
            game.yes()
        } else {
            game.no()
        }
        answer(&mut game, &[]);
        assert_eq!(on_bench(&game, YOU), [left]);
        assert_eq!(discard(&game, YOU).len(), discarded);
    }
    let you = plain().bench(LEAF).hand([FIRE]);
    let game = with([]).played(TEXT, you, plain(), &[]);
    assert_eq!(active_id(&game, YOU), LEAF);
    // 公式 Q&A のマオ&スイレン：HP がまんたんなら、追加でトラッシュできない。
    let you = plain().bench(LEAF).hand([FIRE, GRASS]);
    let game = with([]).played(TEXT, you, plain(), &[]);
    assert_eq!(active_id(&game, YOU), LEAF);
    assert_eq!(hand(&game, YOU).len(), 2);
}

#[effect_test(
    "自分のバトル場の水ポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンのHPを「30」回復する。"
)]
fn a_water_pokemon_goes_back_and_recovers() {
    const TEXT: &str = "自分のバトル場の水ポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンのHPを「30」回復する。";
    for (energy_type, usable) in [(EnergyType::Water, true), (EnergyType::Fire, false)] {
        let you = Side::new().active(pokemon(FIRST).counters(5)).bench(PLAIN);
        let mut game = with([typed(FIRST, energy_type)]).item(TEXT, you, plain());
        assert_eq!(playable(&mut game), usable);
        if usable {
            play(&mut game);
            answer(&mut game, &[]);
            assert_eq!(on_bench(&game, YOU), [2]);
        }
    }
}

#[effect_test(
    "自分のポケモンを1匹選び、HPを「80」回復する。その後、そのポケモンについている超エネルギーを1個選び、トラッシュする。（超エネルギーがついていないポケモンには使えない。）"
)]
fn a_healed_pokemon_loses_an_energy() {
    const TEXT: &str = "自分のポケモンを1匹選び、HPを「80」回復する。その後、そのポケモンについている超エネルギーを1個選び、トラッシュする。（超エネルギーがついていないポケモンには使えない。）";
    let active = pokemon(PLAIN).counters(10).energies([PSYCHIC, FIRE]);
    let you = Side::new().active(active).bench(pokemon(LEAF).counters(1));
    let game = with([]).played(TEXT, you, plain(), &[PLAIN]);
    assert_eq!(
        (counters(&game, YOU), attached(&game, YOU)),
        (2, vec![1, 0])
    );
    assert_eq!(discard(&game, YOU), [CARD, PSYCHIC]);
}

#[effect_test(
    "自分のポケモンを1匹選ぶ。ウラが出るまでコインを投げ、オモテの数×40ダメージぶん、そのポケモンのHPを回復する。"
)]
fn heads_heal_until_tails() {
    const TEXT: &str = "自分のポケモンを1匹選ぶ。ウラが出るまでコインを投げ、オモテの数×40ダメージぶん、そのポケモンのHPを回復する。";
    let you = Side::new().active(pokemon(PLAIN).counters(10));
    let game = flips([Heads, Heads, Tails]).played(TEXT, you, plain(), &[PLAIN]);
    assert_eq!(counters(&game, YOU), 2);
}

/// 公式 Q&A のポケモンブリーダーの育成：山札を見る前にポケモンを決める。
#[effect_test(
    "自分の場のポケモンを2匹まで選び、そのポケモンから進化するカードを、自分の山札からそれぞれ1枚選び、それぞれにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンには使えない。）"
)]
fn two_pokemon_evolve_from_the_deck() {
    const TEXT: &str = "自分の場のポケモンを2匹まで選び、そのポケモンから進化するカードを、自分の山札からそれぞれ1枚選び、それぞれにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンには使えない。）";
    let you = || plain().bench(STAGE1).deck([STAGE2, STAGE1, FIRE]);
    let game = with([]).played(TEXT, you(), plain(), &[PLAIN, STAGE1, STAGE1, STAGE2]);
    assert_eq!(
        (active_id(&game, YOU), bench_ids(&game, YOU)),
        (STAGE1, vec![STAGE2])
    );
    let you = Side::new().active(STAGE1).deck([STAGE2, FIRE]);
    let game = with([]).played(TEXT, you, plain(), &[STAGE1, STAGE2]);
    assert_eq!(active_id(&game, YOU), STAGE2);
    // 進化先のカードが一覧に無いポケモンは選べず、ほかにいなければ使えない。山札に無いだけなら使える（#348）。
    let start = |you| with([]).item(TEXT, you, plain());
    let mut game = start(Side::new().active(LEAF).deck([STAGE1, FIRE]));
    assert!(!playable(&mut game));
    let mut game = start(plain().bench(LEAF).deck([FIRE; 2]));
    assert!(playable(&mut game));
    game.play(CARD);
    assert_eq!(offered(&mut game), [PLAIN]);
}

#[effect_test(
    "自分の手札にあるポケモンを1枚、相手に見せてから、山札にもどす。その後、自分の山札にあるポケモンを1枚、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_pokemon_is_exchanged_with_the_deck() {
    const TEXT: &str = "自分の手札にあるポケモンを1枚、相手に見せてから、山札にもどす。その後、自分の山札にあるポケモンを1枚、相手に見せてから、手札に加える。そして山札を切る。";
    let you = plain().hand([LEAF]).deck([EX, FIRE]);
    let game = with([]).played(TEXT, you, plain(), &[LEAF, EX]);
    assert_eq!(hand(&game, YOU), [EX]);
    assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [FIRE, LEAF]);
}

#[effect_test(
    "「クロスシーバー」は、2枚同時にしか使えない。（効果は、2枚で1回はたらく。） 自分のトラッシュからポケモンまたはサポートを1枚選び、相手に見せて、手札に加える。"
)]
fn two_copies_take_a_card_back() {
    const TEXT: &str = "「クロスシーバー」は、2枚同時にしか使えない。（効果は、2枚で1回はたらく。） 自分のトラッシュからポケモンまたはサポートを1枚選び、相手に見せて、手札に加える。";
    let more = [named_trainer(FIRST, TrainerKind::Item, "クロスシーバー")];
    let you = |copies: usize| {
        let side = plain().discard([LEAF, FIRE, SUPPORTER]);
        side.hand(vec![CARD; copies])
    };
    let mut game = with(more.clone()).item(TEXT, you(0), plain());
    assert!(!playable(&mut game));
    let game = with(more).played(TEXT, you(1), plain(), &[SUPPORTER]);
    assert_eq!(hand(&game, YOU), [SUPPORTER]);
    assert_eq!(discard(&game, YOU), [CARD, CARD, FIRE, LEAF]);
}

#[effect_test(
    "「クロススイッチャー」は、2枚同時にしか使えない。（効果は、2枚で1回はたらく。） 相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、自分のバトルポケモンをベンチポケモンと入れ替える。"
)]
fn two_copies_switch_both_active_pokemon() {
    const TEXT: &str = "「クロススイッチャー」は、2枚同時にしか使えない。（効果は、2枚で1回はたらく。） 相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、自分のバトルポケモンをベンチポケモンと入れ替える。";
    let more = with([named_trainer(
        FIRST,
        TrainerKind::Item,
        "クロススイッチャー",
    )]);
    let you = plain().bench(LEAF).hand([CARD]);
    let game = more.played(TEXT, you, plain().bench(EX), &[EX, LEAF]);
    assert_eq!(
        (active_id(&game, YOU), active_id(&game, OPPONENT)),
        (LEAF, EX)
    );
}

#[effect_test(
    "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。 自分の山札にあるポケモン・トレーナーズ・基本エネルギーを1枚ずつ、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_knock_out_allows_a_search_for_three_kinds() {
    const TEXT: &str = "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。 自分の山札にあるポケモン・トレーナーズ・基本エネルギーを1枚ずつ、相手に見せてから、手札に加える。そして山札を切る。";
    let you = Side::new().active(LEAF).bench(PLAIN);
    let you = you.deck([FIRE, EX, ITEM, GRASS, FIRE]);
    let mut game = with([]).item(TEXT, you, plain());
    assert!(!playable(&mut game));
    struck(&mut game);
    finish_knock_outs(&mut game);
    game.play(CARD);
    answer(&mut game, &[EX, ITEM, GRASS]);
    assert_eq!(hand(&game, YOU), [EX, FIRE, GRASS, ITEM]);
}

#[effect_test(
    "このカードを使ったら、自分の番は終わる。 自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。）"
)]
fn evolving_ends_the_turn() {
    const TEXT: &str = "このカードを使ったら、自分の番は終わる。 自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。）";
    let you = plain().deck([FIRE, STAGE1, FIRE]);
    let mut game = with([]).played(TEXT, you, plain(), &[STAGE1]);
    assert_eq!(active_id(&game, YOU), STAGE1);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

#[effect_test("エネルギーがついている自分のポケモンを2匹まで選び、HPをそれぞれ「30」回復する。")]
fn pokemon_with_energies_recover() {
    const TEXT: &str =
        "エネルギーがついている自分のポケモンを2匹まで選び、HPをそれぞれ「30」回復する。";
    let with_energy = |id, count| pokemon(id).energies([FIRE]).counters(count);
    let you = Side::new().active(with_energy(PLAIN, 5));
    let you = you
        .bench(pokemon(LEAF).counters(3))
        .bench(with_energy(EX, 2));
    let mut game = with([]).item(TEXT, you, plain());
    game.play(CARD);
    assert_eq!(offered(&mut game), [PLAIN, EX]);
    answer(&mut game, &[PLAIN, EX]);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (2, vec![3, 0])
    );
}

#[effect_test(
    "コインを1回投げる。オモテなら8枚、ウラなら3枚、自分の山札を下から見て、その中からカードを1枚選び、手札に加える。残りのカードは山札にもどして切る。"
)]
fn a_coin_decides_how_deep_to_look() {
    const TEXT: &str = "コインを1回投げる。オモテなら8枚、ウラなら3枚、自分の山札を下から見て、その中からカードを1枚選び、手札に加える。残りのカードは山札にもどして切る。";
    for (coin, seen) in [(Heads, vec![FIRE, GRASS]), (Tails, vec![FIRE])] {
        let card = trainer(CARD.0, TrainerKind::Item, TEXT);
        let you = plain().hand([CARD]).deck([GRASS, FIRE, FIRE, FIRE]);
        let mut game = flips([coin]).game(holder(), card, you, plain());
        game.play(CARD);
        assert_eq!(offered(&mut game), seen);
        answer(&mut game, &[FIRE]);
        assert_eq!((hand(&game, YOU), deck_size(&game, YOU)), (vec![FIRE], 3));
    }
}

#[effect_test(
    "好きな歌を歌いながら、自分の山札を3枚引く。相手は、その歌が上手だと思ったら、はくしゅをしてもよい。"
)]
fn singing_draws_three_cards() {
    const TEXT: &str = "好きな歌を歌いながら、自分の山札を3枚引く。相手は、その歌が上手だと思ったら、はくしゅをしてもよい。";
    let game = with([]).played(TEXT, plain().deck([LEAF; 4]), plain(), &[]);
    assert_eq!(hand(&game, YOU), [LEAF; 3]);
}

#[effect_test(
    "相手の手札を見る。のぞむなら、その中からサポートを1枚選び、そのサポートの効果を、このカードの効果として使う。"
)]
fn a_supporter_in_the_opponents_hand_is_used() {
    const TEXT: &str = "相手の手札を見る。のぞむなら、その中からサポートを1枚選び、そのサポートの効果を、このカードの効果として使う。";
    let you = || plain().deck([LEAF; 4]);
    let borrow = |hand: &[CardId]| {
        let more = [
            drawer(FIRST),
            trainer(SECOND.0, TrainerKind::Supporter, TEXT),
        ];
        with(more).played(TEXT, you(), plain().hand(hand.iter().copied()), &[])
    };
    let mut game = borrow(&[EX, FIRST]);
    game.yes();
    answer(&mut game, &[FIRST]);
    assert_eq!(hand(&game, YOU), [LEAF; 3]);
    assert_eq!(hand(&game, OPPONENT), [EX, FIRST]);

    // 選ばずに終えられる
    let mut game = borrow(&[EX, FIRST]);
    game.no();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(hand(&game, YOU), []);

    // 同じカードの効果を使っても、次で終えられる
    let mut game = borrow(&[SECOND]);
    game.yes();
    answer(&mut game, &[SECOND]);
    game.no();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));

    // 相手の手札にサポートが無ければ、聞かれない
    let mut game = borrow(&[EX]);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

/// 公式 Q&A のシロナ&カトレア：追加のコストを払えば、トラッシュにサポートが無くても使える。
#[effect_test(
    "自分のトラッシュにあるサポート（「シロナ&カトレア」とこのカードの効果でトラッシュされたカードをのぞく）を1枚、相手に見せてから、手札に加える。 追加で、このカードを使うときに、自分の手札を1枚トラッシュしてよい。その場合、自分の山札を3枚引く。"
)]
fn a_supporter_comes_back_with_more_cards() {
    const TEXT: &str = "自分のトラッシュにあるサポート（「シロナ&カトレア」とこのカードの効果でトラッシュされたカードをのぞく）を1枚、相手に見せてから、手札に加える。 追加で、このカードを使うときに、自分の手札を1枚トラッシュしてよい。その場合、自分の山札を3枚引く。";
    let more = [
        named_trainer(FIRST, TrainerKind::Supporter, "シロナ&カトレア"),
        trainer(SECOND.0, TrainerKind::Supporter, NOT_TESTED),
    ];
    let you = || plain().hand([SUPPORTER]).deck([LEAF; 4]);
    let mut game = with(more.clone()).played(TEXT, you().discard([SECOND]), plain(), &[]);
    game.yes();
    answer(&mut game, &[SUPPORTER, SECOND]);
    assert_eq!(hand(&game, YOU), [LEAF, LEAF, LEAF, SECOND]);
    // 払うかは聞かれない
    let game = with(more.clone()).played(TEXT, you(), plain(), &[]);
    assert_eq!(hand(&game, YOU), [LEAF; 3]);
    assert_eq!(discard(&game, YOU), [CARD, SUPPORTER]);
    let mut game = with(more).item(TEXT, plain().discard([FIRST]), plain());
    assert!(!playable(&mut game));
}

#[effect_test(
    "自分のバトルポケモンのHPを「20」回復する。その後、コインを1回投げオモテなら、この「当たりつきアイス」はトラッシュせずに、手札にもどす。"
)]
fn heads_return_the_card_to_the_hand() {
    const TEXT: &str = "自分のバトルポケモンのHPを「20」回復する。その後、コインを1回投げオモテなら、この「当たりつきアイス」はトラッシュせずに、手札にもどす。";
    for (coin, kept) in [(Heads, vec![CARD]), (Tails, vec![])] {
        let more = with([named_trainer(FIRST, TrainerKind::Item, "当たりつきアイス")]);
        let you = Side::new().active(pokemon(PLAIN).counters(5));
        let game = more.coins([coin]).played(TEXT, you, plain(), &[]);
        assert_eq!((hand(&game, YOU), counters(&game, YOU)), (kept, 3));
    }
}

#[effect_test(
    "自分の山札から基本エネルギーを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。 追加で、このカードを使うときに、自分の手札を5枚トラッシュしてよい。その場合、それぞれちがうタイプのポケモンも3枚まで選び、手札に加えられる。"
)]
fn a_discarded_hand_brings_pokemon_of_different_types() {
    const TEXT: &str = "自分の山札から基本エネルギーを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。 追加で、このカードを使うときに、自分の手札を5枚トラッシュしてよい。その場合、それぞれちがうタイプのポケモンも3枚まで選び、手札に加えられる。";
    let you = plain()
        .hand([ITEM; 5])
        .deck([GRASS, LEAF, EX, STAGE1, PLAIN, FIRE]);
    let mut game = with([]).played(TEXT, you, plain(), &[]);
    game.yes();
    answer(
        &mut game,
        &[ITEM, ITEM, ITEM, ITEM, ITEM, FIRE, GRASS, EX, LEAF, STAGE1],
    );
    assert_eq!(hand(&game, YOU), [EX, STAGE1, FIRE, GRASS, LEAF]);
}

#[effect_test(
    "自分の山札にある「スタジアム」を1枚、相手に見せてから、手札に加える。そして山札を切る。 追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。その場合、「ポケモンのどうぐ」と「特殊エネルギー」も1枚ずつ手札に加えられる。"
)]
fn discarded_cards_bring_a_tool_and_a_special_energy() {
    const TEXT: &str = "自分の山札にある「スタジアム」を1枚、相手に見せてから、手札に加える。そして山札を切る。 追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。その場合、「ポケモンのどうぐ」と「特殊エネルギー」も1枚ずつ手札に加えられる。";
    for (pays, found) in [
        (true, vec![FIELD, SPECIAL, TOOL]),
        (false, vec![FIRE, FIRE, FIELD]),
    ] {
        let you = plain().hand([FIRE; 2]).deck([FIELD, TOOL, SPECIAL, GRASS]);
        let mut game = with([]).played(TEXT, you, plain(), &[]);
        if pays {
            game.yes();
            answer(&mut game, &[FIRE, FIRE, FIELD, TOOL, SPECIAL]);
        } else {
            game.no();
            answer(&mut game, &[FIELD]);
        }
        assert_eq!(hand(&game, YOU), found);
    }
}

#[effect_test(
    "自分の山札にある「ポケモンGX」を1枚、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_pokemon_gx_is_searched() {
    const TEXT: &str =
        "自分の山札にある「ポケモンGX」を1枚、相手に見せてから、手札に加える。そして山札を切る。";
    let you = plain().deck([EX, FIRST, FIRE]);
    let more = with([has_tag(FIRST, "ためすGX", &[CardTag::Gx, CardTag::RuleBox])]);
    let game = more.played(TEXT, you, plain(), &[FIRST]);
    assert_eq!(hand(&game, YOU), [FIRST]);
}

#[effect_test(
    "自分の山札を上から5枚オモテにして、相手にその中からカードを2枚選んでもらう。自分は選ばれたカードをトラッシュし、残りのカードは手札に加える。"
)]
fn the_opponent_chooses_two_cards_to_discard() {
    const TEXT: &str = "自分の山札を上から5枚オモテにして、相手にその中からカードを2枚選んでもらう。自分は選ばれたカードをトラッシュし、残りのカードは手札に加える。";
    let you = plain().deck([FIRE, GRASS, LEAF, EX, ITEM, WATER]);
    let mut game = with([]).item(TEXT, you, plain());
    game.play(CARD);
    pick_by(&mut game, OPPONENT, GRASS);
    pick_by(&mut game, OPPONENT, EX);
    main_phase(&mut game);
    assert_eq!(discard(&game, YOU), [EX, CARD, GRASS]);
    assert_eq!(hand(&game, YOU), [FIRE, LEAF, ITEM]);
}

/// 公式 Q&A のローラースケーター：山札が無くても、手札をトラッシュできる。
#[effect_test(
    "自分の手札を1枚トラッシュする。その後、山札を2枚引く。トラッシュしたカードがエネルギーなら、さらに2枚引く。"
)]
fn a_discarded_energy_draws_more() {
    const TEXT: &str = "自分の手札を1枚トラッシュする。その後、山札を2枚引く。トラッシュしたカードがエネルギーなら、さらに2枚引く。";
    for (card, cards) in [(FIRE, 4), (EX, 2)] {
        let you = plain().hand([card]).deck([LEAF; 5]);
        let game = with([]).played(TEXT, you, plain(), &[]);
        assert_eq!(hand(&game, YOU), vec![LEAF; cards]);
    }
    let game = with([]).played(TEXT, plain().hand([FIRE]), plain(), &[]);
    assert_eq!(discard(&game, YOU), [CARD, FIRE]);
}

// --- スタジアム ---

/// 公式 Q&A のルミナスメイズの森：投げなおしは 1 回だけ。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモンのワザでコインを投げたとき、そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。"
)]
fn coins_of_attacks_are_flipped_again() {
    const TEXT: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモンのワザでコインを投げたとき、そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。";
    for (again, damage) in [(true, 6), (false, 1)] {
        let user = with_text(plus(10), "コインを1回投げオモテなら、50ダメージ追加。");
        let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
        let table = flips([Tails, Heads]);
        let mut game = table.game(user, card, me().stadium(CARD), plain());
        hit(&mut game);
        if again {
            game.yes()
        } else {
            game.no()
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の場のポケモンについている「ポケモンのどうぐ」を1枚選び、手札にもどしてよい。"
)]
fn a_tool_returns_to_the_hand() {
    const TEXT: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の場のポケモンについている「ポケモンのどうぐ」を1枚選び、手札にもどしてよい。";
    let you = plain().bench(pokemon(LEAF).tools([TOOL]));
    let mut game = with([]).stadium(TEXT, you, &[TOOL]);
    assert_eq!(hand(&game, YOU), [TOOL]);
    assert!(!game.offers(Choice::UseStadium));
}

#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札を上から3枚トラッシュしてよい。その場合、その中にあるグッズをすべて、相手に見せて、手札に加える。"
)]
fn items_on_top_of_the_deck_are_taken() {
    const TEXT: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札を上から3枚トラッシュしてよい。その場合、その中にあるグッズをすべて、相手に見せて、手札に加える。";
    let you = plain().deck([ITEM, FIRE, ITEM, ITEM]);
    let game = with([]).stadium(TEXT, you, &[]);
    assert_eq!(hand(&game, YOU), [ITEM, ITEM]);
    assert_eq!(discard(&game, YOU), [FIRE]);
}

#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の鋼ポケモンとドラゴンポケモン全員のHPを、それぞれ「30」回復してよい。"
)]
fn two_types_of_pokemon_recover() {
    const TEXT: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の鋼ポケモンとドラゴンポケモン全員のHPを、それぞれ「30」回復してよい。";
    let more = [
        typed(FIRST, EnergyType::Metal),
        typed(SECOND, EnergyType::Dragon),
    ];
    let hurt = |id| pokemon(id).counters(5);
    let you = Side::new()
        .active(hurt(PLAIN))
        .bench(hurt(FIRST))
        .bench(hurt(SECOND));
    let game = with(more).stadium(TEXT, you, &[]);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (5, vec![2, 2])
    );
}

#[effect_test(
    "自分の場にポケモンが6匹いるプレイヤーは、自分の番ごとに1回、自分のポケモン全員のHPを、それぞれ「10」回復してよい。"
)]
fn a_full_field_recovers() {
    const TEXT: &str = "自分の場にポケモンが6匹いるプレイヤーは、自分の番ごとに1回、自分のポケモン全員のHPを、それぞれ「10」回復してよい。";
    let field = |count| {
        let active = Side::new().active(pokemon(PLAIN).counters(5));
        (1..count).fold(active, |side, _| side.bench(pokemon(LEAF).counters(2)))
    };
    let game = with([]).stadium(TEXT, field(6), &[]);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (4, vec![1; 5])
    );
    let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
    let mut game = with([]).game(holder(), card, field(5).stadium(CARD), plain());
    assert!(!game.offers(Choice::UseStadium));
}

// --- ポケモンのどうぐ ---

#[effect_test(
    "おたがいの番の終わりに、このカードをつけているポケモンにダメカンが3個以上のっているなら、そのポケモンのHPを「30」回復する。その後、このカードをトラッシュする。"
)]
fn a_hurt_pokemon_recovers_at_the_end_of_the_turn() {
    const TEXT: &str = "おたがいの番の終わりに、このカードをつけているポケモンにダメカンが3個以上のっているなら、そのポケモンのHPを「30」回復する。その後、このカードをトラッシュする。";
    for (before, after, used) in [(4, 1, vec![CARD]), (2, 2, vec![])] {
        let you = Side::new().active(pokemon(PLAIN).tools([CARD]).counters(before));
        let mut game = with([]).tool(TEXT, you, plain());
        game.end_turn();
        game.decision();
        assert_eq!(counters(&game, YOU), after);
        assert_eq!(discard(&game, YOU), used);
    }
}

#[effect_test(
    "おたがいの番の終わりに、このカードをつけているポケモンの残りHPが「30」以下でダメカンがのっているなら、そのポケモンのHPを「120」回復する。その後、このカードをトラッシュする。"
)]
fn a_pokemon_with_little_hp_recovers() {
    const TEXT: &str = "おたがいの番の終わりに、このカードをつけているポケモンの残りHPが「30」以下でダメカンがのっているなら、そのポケモンのHPを「120」回復する。その後、このカードをトラッシュする。";
    for (before, after) in [(27, 15), (26, 26)] {
        let you = Side::new().active(pokemon(PLAIN).tools([CARD]).counters(before));
        let mut game = with([]).tool(TEXT, you, plain());
        game.end_turn();
        game.decision();
        assert_eq!(counters(&game, YOU), after);
    }
}

#[effect_test(
    "おたがいの番の終わりに、このカードをつけているポケモンが特殊状態なら、そのポケモンの特殊状態をすべて回復する。その後、このカードをトラッシュする。"
)]
fn conditions_are_cured_at_the_end_of_the_turn() {
    const TEXT: &str = "おたがいの番の終わりに、このカードをつけているポケモンが特殊状態なら、そのポケモンの特殊状態をすべて回復する。その後、このカードをトラッシュする。";
    let active = pokemon(PLAIN).tools([CARD]);
    let you = Side::new().active(active.condition(SpecialCondition::Poisoned));
    let mut game = with([]).tool(TEXT, you, plain());
    game.end_turn();
    game.decision();
    assert!(!is(&game, YOU, SpecialCondition::Poisoned));
    assert_eq!(discard(&game, YOU), [CARD]);
}

#[effect_test(
    "このカードをつけている炎ポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンをやけどにする。"
)]
fn the_attacker_is_burned() {
    const TEXT: &str = "このカードをつけている炎ポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンをやけどにする。";
    for (id, burned) in [(PLAIN, true), (STAGE1, false)] {
        let you = Side::new().active(pokemon(id).tools([CARD])).deck([FIRE]);
        let table = flips([Tails]);
        let mut game = table.tool(TEXT, you, plain());
        struck(&mut game);
        assert_eq!(is(&game, OPPONENT, SpecialCondition::Burned), burned);
    }
}

#[effect_test(
    "このカードをつけている、名前に「エーフィV」または「ブラッキーV」とつくポケモンは、相手が手札からサポートを出して使ったとき、その効果を受けない。"
)]
fn named_pokemon_are_safe_from_supporters() {
    const TEXT: &str = "このカードをつけている、名前に「エーフィV」または「ブラッキーV」とつくポケモンは、相手が手札からサポートを出して使ったとき、その効果を受けない。";
    let more = [
        v(FIRST, "エーフィV"),
        v(SECOND, "ブラッキーV"),
        trainer(
            FOURTH.0,
            TrainerKind::Supporter,
            "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        ),
    ];
    for (id, safe) in [(FIRST, true), (SECOND, true), (EX, false)] {
        let opponent = plain().bench(pokemon(id).tools([CARD]));
        let mut game = with(more.clone()).tool(TEXT, plain().hand([FOURTH]), opponent);
        let card = game.in_hand(YOU, FOURTH);
        if game.offers(Choice::Play { card }) {
            game.apply(Choice::Play { card });
            answer(&mut game, &[]);
        }
        assert_eq!(active_id(&game, OPPONENT) == PLAIN, safe);
    }
}

#[effect_test(
    "このカードをつけている、名前に「シャワーズV」または「サンダースV」または「ブースターV」とつくポケモンがワザを使うためのエネルギーは、無色エネルギー1個ぶん少なくなる。"
)]
fn named_pokemon_attack_for_less() {
    const TEXT: &str = "このカードをつけている、名前に「シャワーズV」または「サンダースV」または「ブースターV」とつくポケモンがワザを使うためのエネルギーは、無色エネルギー1個ぶん少なくなる。";
    let names = [
        (FIRST, "シャワーズVMAX"),
        (SECOND, "サンダースV"),
        (THIRD, "ブースターV"),
    ];
    let more = names.map(|(id, name)| costly(id, name, &[EnergyType::Colorless]));
    let other = costly(FOURTH, "イーブイV", &[EnergyType::Colorless]);
    let more: Vec<_> = more.into_iter().chain([other]).collect();
    for (id, usable) in [
        (FIRST, true),
        (SECOND, true),
        (THIRD, true),
        (FOURTH, false),
    ] {
        let you = Side::new().active(pokemon(id).tools([CARD]));
        let mut game = with(more.clone()).tool(TEXT, you, plain());
        assert_eq!(game.offered_attacks().len(), usize::from(usable));
    }
}

#[effect_test(
    "このカードをつけている、名前に「ニンフィアV」とつくポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。"
)]
fn a_named_pokemon_gives_up_fewer_prizes() {
    const TEXT: &str = "このカードをつけている、名前に「ニンフィアV」とつくポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。";
    for (name, left) in [("ニンフィアV", 5), ("エーフィV", 4)] {
        let mut target = named(FIRST, name, 100);
        target.prizes = PrizeCount(2);
        let opponent = Side::new().active(pokemon(FIRST).tools([CARD])).bench(LEAF);
        let mut game = with([CardData::Pokemon(target)]).tool(TEXT, plain(), opponent);
        hit(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(prizes(&game, YOU), left);
    }
}

#[effect_test(
    "このカードをつけている、名前に「リーフィアV」または「グレイシアV」とつくポケモンのにげるためのエネルギーと弱点は、すべてなくなる。"
)]
fn named_pokemon_lose_weakness_and_retreat_cost() {
    const TEXT: &str = "このカードをつけている、名前に「リーフィアV」または「グレイシアV」とつくポケモンのにげるためのエネルギーと弱点は、すべてなくなる。";
    for (name, damage) in [
        ("リーフィアV", 10),
        ("グレイシアVMAX", 10),
        ("エーフィV", 20),
    ] {
        let more = [CardData::Pokemon(weak_to_fire(FIRST, name))];
        let side = || Side::new().active(pokemon(FIRST).tools([CARD])).bench(LEAF);
        let mut game = with(more.clone()).tool(TEXT, plain(), side());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
        let mut game = with(more).tool(TEXT, side(), plain());
        assert_eq!(game.offers(Choice::Retreat), damage == 10);
    }
}

#[effect_test(
    "このカードをつけている「ザシアンV」が使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
)]
fn a_named_pokemon_deals_more() {
    const TEXT: &str = "このカードをつけている「ザシアンV」が使うワザの、相手のバトルポケモンへのダメージは「+30」される。";
    let more = [v(FIRST, "ザシアンV")];
    for (id, damage) in [(FIRST, 13), (EX, 10)] {
        let you = Side::new().active(pokemon(id).tools([CARD]));
        let mut game = with(more.clone()).tool(TEXT, you, plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("このカードをつけている「ザマゼンタV」の最大HPは「70」大きくなる。")]
fn a_named_pokemon_has_more_hp() {
    const TEXT: &str = "このカードをつけている「ザマゼンタV」の最大HPは「70」大きくなる。";
    let more = [v(FIRST, "ザマゼンタV")];
    for (id, left) in [(FIRST, 6), (EX, 5)] {
        let target = pokemon(id).tools([CARD]).counters(25);
        let opponent = Side::new().active(target).bench(LEAF);
        let mut game = with(more.clone()).tool(TEXT, plain(), opponent);
        hit(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(prizes(&game, YOU), left);
    }
}

#[effect_test(
    "このカードをつけている鋼ポケモンは、相手のポケモンから受けるワザのダメージが「-30」され、弱点もなくなる。"
)]
fn a_metal_pokemon_takes_less_without_weakness() {
    const TEXT: &str = "このカードをつけている鋼ポケモンは、相手のポケモンから受けるワザのダメージが「-30」され、弱点もなくなる。";
    let mut metal = weak_to_fire(FIRST, "はがねのポケモン");
    metal.pokemon_type = EnergyType::Metal;
    let more = [metal, weak_to_fire(SECOND, "ほのおのポケモン")].map(CardData::Pokemon);
    for (id, damage) in [(FIRST, 7), (SECOND, 20)] {
        let opponent = Side::new().active(pokemon(id).tools([CARD]));
        let mut game = with(more.clone()).tool(TEXT, plain(), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このカードをつけているポケモンがバトル場にいるかぎり、自分のポケモン全員は、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）"
)]
fn everyone_is_safe_from_effects_of_attacks() {
    const TEXT: &str = "このカードをつけているポケモンがバトル場にいるかぎり、自分のポケモン全員は、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）";
    let tooled = |id| pokemon(id).tools([CARD]);
    for (opponent, poisoned) in [
        (Side::new().active(tooled(PLAIN)), false),
        (plain().bench(tooled(LEAF)), true),
    ] {
        let user = with_text(Some((30, None)), "相手のバトルポケモンをどくにする。");
        let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
        let mut game = with([]).game(user, card, me(), opponent);
        hit(&mut game);
        assert_eq!(is(&game, OPPONENT, SpecialCondition::Poisoned), poisoned);
    }
}

#[effect_test(
    "このカードをつけているポケモンが使うワザのダメージで、相手のバトルポケモンの弱点を計算するとき、弱点は「×3」としてダメージ計算をする。"
)]
fn weakness_counts_three_times() {
    const TEXT: &str = "このカードをつけているポケモンが使うワザのダメージで、相手のバトルポケモンの弱点を計算するとき、弱点は「×3」としてダメージ計算をする。";
    let weak = [CardData::Pokemon(weak_to_fire(FIRST, "よわいポケモン"))];
    let you = Side::new().active(pokemon(LEAF).tools([CARD]));
    let mut user = named(SECOND, "ほのおのポケモン", 300);
    user.attacks[0] = attack(Some((50, None)), "");
    let more = weak.into_iter().chain([CardData::Pokemon(user)]);
    let mut game = with(more).tool(
        TEXT,
        you.bench(pokemon(SECOND).tools([CARD])),
        Side::new().active(FIRST),
    );
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 10);
}

// --- 言い回しの読み替え ---

#[test]
fn a_pokemon_v_gets_one_energy_from_a_double_energy() {
    const TEXT: &str = "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。「ポケモン【V】・【GX】」についているなら、無色エネルギー1個ぶんとしてはたらく。";
    let cost = [EnergyType::Colorless; 2];
    let CardData::Pokemon(costly_v) = costly(SECOND, "ためすV", &cost) else {
        unreachable!()
    };
    let more = [
        costly(FIRST, "ふつう", &cost),
        CardData::Pokemon(tagged(costly_v, [CardTag::V, CardTag::RuleBox])),
        special(THIRD, "ツインエネルギー", TEXT),
    ];
    for (id, usable) in [(FIRST, true), (SECOND, false)] {
        let you = Side::new().active(pokemon(id).energies([THIRD]));
        let mut game = with(more.clone()).ability(NOT_TESTED, you, plain());
        assert_eq!(game.offered_attacks().len(), usize::from(usable));
    }
}

#[test]
fn trainers_are_taken_from_the_top_seven_cards() {
    const TEXT: &str = "自分の山札を上から7枚見る。その中にあるトレーナーズを2枚まで、相手に見せてから、手札に加えてよい。残りのカードは山札にもどして切る。";
    let you = plain().deck([ITEM, FIRE, FIRE, SUPPORTER, FIRE, FIRE, ITEM, TOOL]);
    let game = with([]).played(TEXT, you, plain(), &[ITEM, SUPPORTER]);
    assert_eq!(hand(&game, YOU), [ITEM, SUPPORTER]);
    assert_eq!(deck_size(&game, YOU), 6);
}

#[test]
fn a_benched_pokemon_is_hit_as_well() {
    const TEXT: &str = "相手のベンチポケモンを1匹選び、そのポケモンにも20ダメージ。［ベンチへのダメージは弱点・抵抗力の計算をしない。］";
    let opponent = plain().bench(LEAF).bench(EX);
    let game = with([]).attack(Some((50, None)), TEXT, me(), opponent, &[EX]);
    assert_eq!(counters(&game, OPPONENT), 5);
    assert_eq!(on_bench(&game, OPPONENT), [0, 2]);
}

/// 公式 Q&A のバルジーナ「ほねふうじ」：ベンチにもどれば、進化できる。
#[effect_test("次の相手の番、このワザを受けたポケモンは、手札からポケモンを出して進化できない。")]
fn a_sealed_pokemon_evolves_after_going_back_to_the_bench() {
    const TEXT: &str =
        "次の相手の番、このワザを受けたポケモンは、手札からポケモンを出して進化できない。";
    let sealed = pokemon(PLAIN).energies([FIRE]);
    let opponent = Side::new().active(sealed).bench(LEAF).hand([STAGE1]);
    let opponent = opponent.deck([FIRE; 3]);
    let mut game = with([]).attack(Some((20, None)), TEXT, me(), opponent, &[]);
    game.decision();
    let card = game.in_hand(OPPONENT, STAGE1);
    let target = game.active(OPPONENT).card();
    assert!(!game.offers(Choice::Evolve { card, target }));
    retreat(&mut game, LEAF);
    assert!(game.offers(Choice::Evolve { card, target }));
}

/// 公式 Q&A のアギルダー「ニンジャトルネード」：バトル場に出てから進化したときと、前の相手の番に出たときは、
/// 使えない。
#[effect_test(
    "この番、このポケモンがベンチからバトル場に出ていたなら、このワザは草エネルギー1個で使える。"
)]
fn a_pokemon_from_the_bench_attacks_for_less() {
    const TEXT: &str = "この番、このポケモンがベンチからバトル場に出ていたなら、このワザは草エネルギー1個で使える。";
    let user = || {
        let mut user = with_text(Some((120, None)), TEXT);
        user.attacks[0].cost = [
            EnergyType::Grass,
            EnergyType::Colorless,
            EnergyType::Colorless,
        ]
        .to_vec();
        user
    };
    for (energy, usable) in [(GRASS, 1), (FIRE, 0)] {
        let you = Side::new().active(pokemon(LEAF).energies([FIRE]));
        let you = you.bench(pokemon(HOLDER).energies([energy]));
        let mut game = with([]).game(user(), no_card(), you, plain());
        retreat(&mut game, HOLDER);
        assert_eq!(game.offered_attacks().len(), usable);
    }

    let mut evolution = user();
    evolution.stage = Stage::Stage1;
    evolution.evolves_from = Some("ふつうのポケモン".to_owned());
    let you = Side::new().active(pokemon(LEAF).energies([FIRE]));
    let you = you.bench(pokemon(PLAIN).energies([GRASS])).hand([HOLDER]);
    let mut game = with([]).game(evolution, no_card(), you, plain());
    retreat(&mut game, PLAIN);
    evolve(&mut game, HOLDER);
    assert_eq!(game.id_of(game.active(YOU).card()), HOLDER);
    assert!(game.offered_attacks().is_empty());

    let mut strong = named(FIRST, "つよいポケモン", 300);
    strong.attacks[0] = attack(Some((300, None)), "");
    let opponent = plain().bench(pokemon(HOLDER).energies([GRASS]));
    let more = with([CardData::Pokemon(strong)]);
    let you = Side::new().active(FIRST);
    let mut game = more.game(user(), no_card(), you, opponent.deck([FIRE; 3]));
    hit(&mut game);
    finish_knock_outs(&mut game);
    assert_eq!(game.decision().player(), OPPONENT);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), HOLDER);
    assert!(game.offered_attacks().is_empty());
}

#[effect_test(
    "自分の山札から「ケムッソ」「カラサリス」「アゲハント」「マユルド」「ドクケイル」を好きなだけ選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn any_number_of_five_named_pokemon_are_searched() {
    const TEXT: &str = "自分の山札から「ケムッソ」「カラサリス」「アゲハント」「マユルド」「ドクケイル」を好きなだけ選び、相手に見せて、手札に加える。そして山札を切る。";
    let family = [
        named_card(FIRST, "ケムッソ"),
        named_card(SECOND, "カラサリス"),
        named_card(THIRD, "アゲハント"),
        named_card(FOURTH, "マユルド"),
        named_card(FIFTH, "ドクケイル"),
    ];
    let all = [FIRST, FIRST, SECOND, THIRD, FOURTH, FIFTH];
    for picks in [&all[..], &[FIFTH], &[]] {
        let you = deck(&all).deck([LEAF]);
        let mut game = with(family.clone()).game(with_text(NONE, TEXT), no_card(), you, plain());
        game.use_attack(0);
        assert_eq!(sorted(offered(&mut game)), all[1..]);
        answer(&mut game, picks);
        assert_eq!(hand(&game, YOU), sorted(picks.to_vec()));
        assert_eq!(deck_size(&game, YOU), 7 - picks.len());
    }
}

/// 公式 Q&A のオーダイル「あばれんぼう」：山札が無くても、必ずコインを投げる。
#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、必ず1回使う。コインを1回投げオモテなら、相手の山札を上から5枚トラッシュする。ウラなら、自分の山札を上から5枚トラッシュする。"
)]
fn evolving_mills_either_deck() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、必ず1回使う。コインを1回投げオモテなら、相手の山札を上から5枚トラッシュする。ウラなら、自分の山札を上から5枚トラッシュする。";
    for (coin, decks, discards) in [
        (Heads, [7, 7], [0, 5]),
        (Tails, [7, 7], [5, 0]),
        (Heads, [7, 0], [0, 0]),
        (Tails, [0, 7], [0, 0]),
        (Tails, [3, 7], [3, 0]),
    ] {
        let mut holder = with_ability(TEXT);
        holder.stage = Stage::Stage1;
        holder.evolves_from = Some("ふつうのポケモン".to_owned());
        let [you, opponent] = decks.map(|count| Side::new().active(PLAIN).deck(vec![FIRE; count]));
        let scenario = place(vec![], holder, no_card(), Side::new(), Side::new());
        let scenario = scenario.you(you.hand([HOLDER])).opponent(opponent);
        let mut game = scenario.coins([coin]).build();
        evolve(&mut game, HOLDER);
        assert_eq!(ability_offered(&mut game), None);
        let milled = [YOU, OPPONENT].map(|player| discard(&game, player).len());
        assert_eq!(milled, discards);
        let events = game.state_mut().take_events();
        let coins = events
            .events()
            .filter(|event| matches!(event, ptcg_engine::Event::EffectCoinFlipped { .. }));
        assert_eq!(coins.count(), 1);
    }
}

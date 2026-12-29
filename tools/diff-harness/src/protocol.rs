//! Rust 版と C++ 版のドライバーがやり取りする形（README の「やり取りの形」）。
//!
//! どちらも 1 行 1 つの、空白で区切った文字列。カードは公式のカード ID で書き、
//! C++ 版の ID への読み替えはドライバーが行う。
//! 観測の行は、両者が同じ文字列を書くように決めてあり、文字列のまま比べる。

use std::collections::BTreeSet;
use std::fmt;

use ptcg_engine::{AttackIndex, CardId, CoinFace, PlayerId};

/// 場のポケモンの位置。両者でベンチの並びの扱い（入れ替えはその場、取り除くと詰める）が同じなので、
/// 位置で同じポケモンを指せる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pos {
    /// バトル場。
    Active,
    /// ベンチの何番目か。
    Bench(usize),
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Pos::Active => write!(f, "a"),
            Pos::Bench(i) => write!(f, "b{i}"),
        }
    }
}

/// 番の中の行動。選択肢の比較にも、そのまま文字列にして使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// たねポケモンをベンチに出す。
    Play(CardId),
    /// 手札のカードで、場のポケモンを進化させる。
    Evolve(CardId, Pos),
    /// 手札のエネルギーをつける。
    Attach(CardId, Pos),
    /// 手札のポケモンのどうぐをつける。
    Tool(CardId, Pos),
    /// 自分の場のポケモンの特性を使う。
    Ability(Pos),
    /// 自分の場の化石をトラッシュする。
    DiscardFossil(Pos),
    /// 場のスタジアムの効果を使う。
    Stadium,
    /// バトルポケモンの何番目のワザを使う。
    Attack(AttackIndex),
    /// ほかのカードの何番目のワザを使う。
    AttackOf(CardId, AttackIndex),
    /// ベンチのポケモンが、このカードの何番目のワザを使う。
    BenchAttack(Pos, CardId, AttackIndex),
    /// にげる。
    Retreat,
    /// 番を終える。
    End,
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Action::Play(id) => write!(f, "play:{}", id.0),
            Action::Evolve(id, pos) => write!(f, "evolve:{}:{pos}", id.0),
            Action::Attach(id, pos) => write!(f, "attach:{}:{pos}", id.0),
            Action::Tool(id, pos) => write!(f, "tool:{}:{pos}", id.0),
            Action::Ability(pos) => write!(f, "ability:{pos}"),
            Action::DiscardFossil(pos) => write!(f, "discard:{pos}"),
            Action::Stadium => write!(f, "stadium"),
            Action::Attack(index) => write!(f, "attack:{}", index.0),
            Action::AttackOf(id, index) => write!(f, "attackof:{}:{}", id.0, index.0),
            Action::BenchAttack(pos, id, index) => {
                write!(f, "benchattack:{pos}:{}:{}", id.0, index.0)
            }
            Action::Retreat => write!(f, "retreat"),
            Action::End => write!(f, "end"),
        }
    }
}

/// 対戦の記録の 1 行。Rust 版が書き、ドライバーが読んで C++ 版で同じ対戦を進める。
///
/// 判断の行（[`crate::compare::is_decision`]）は 1 つが 1 つの判断。準備のベンチ、サイド、効果の中と
/// コストで選ぶカードは、Rust 版では 1 つずつ、C++ 版ではまとめて選ぶので、まとめて 1 つにする。
/// 山札の並びとコインは判断ではなく、C++ 版が山札を切るたび・コインを投げるたびに、順に使う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// 対戦の始まり。対戦の番号。
    Game(u64),
    /// デッキ（60 枚、渡した順）。
    Deck(PlayerId, Vec<CardId>),
    /// 山札を切ったあとの並び。下から上の順で、最後が山札の上。
    Shuffle(PlayerId, Vec<CardId>),
    /// 先攻のプレイヤー。
    First(PlayerId),
    /// 準備でバトル場に出すたねポケモン。
    Active(PlayerId, CardId),
    /// 準備でベンチに出すたねポケモン。空でもよい。
    Bench(PlayerId, Vec<CardId>),
    /// 番の中の行動。
    Main(PlayerId, Action),
    /// にげるためにトラッシュするエネルギー 1 枚。
    DiscardEnergy(PlayerId, CardId),
    /// にげたあと、バトル場に出すベンチのポケモン。
    Switch(PlayerId, Pos),
    /// きぜつのあと、バトル場に出すベンチのポケモン。
    Promote(PlayerId, Pos),
    /// とるサイドの位置。判断の始めのサイドの並びで数える。
    Prizes(PlayerId, Vec<usize>),
    /// 効果の中か、使うためのコストで選ぶカードとポケモン。選んだ順に並べ、空もある。
    /// カードの書き方は README の「選ぶカードの書き方」。
    Pick(PlayerId, Vec<String>),
    /// 「のぞむなら」の部分を行うか。
    YesNo(PlayerId, bool),
    /// 同じ時期に働く効果を行う順の、出どころのカード。最後の 1 つは書かない。
    Order(PlayerId, Vec<CardId>),
    /// 引き直した相手が追加で引く枚数。
    DrawCount(PlayerId, u8),
    /// 効果の中から 1 つを選んだ番号（0 から）。
    Option(PlayerId, u8),
    /// 次に投げるコインの結果。判断ではなく、C++ 版はコインを投げるたびに順に使う。
    Coin(CoinFace),
    /// 手札から、選ばせずに山札かトラッシュへ動いたカード。判断ではなく、C++ 版が乱数で選ぶ
    /// （「オモテを見ないで選び」）ときに、同じカードにするのに使う。
    LeftHand(PlayerId, Vec<CardId>),
    /// 山札にもどして切らなかったときの、もどした直後の並び。下から上の順。判断ではなく、C++ 版が
    /// 乱数で並べて山札の下にもどすときに、同じ並びにするのに使う。
    PutBack(PlayerId, Vec<CardId>),
    /// 番の中の行動のほかで、宣言して使う特性を使うか。使わなければ `None`。
    Declare(PlayerId, Option<Action>),
    /// 2 回目のワザ。使わなければ `None`。
    Second(PlayerId, Option<Action>),
    /// このワザとして使うワザ。選ばなければ `None`。
    PickAttack(PlayerId, Option<Action>),
    /// 対戦の終わり。
    End,
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Event::Game(index) => write!(f, "game {index}"),
            Event::Deck(player, ids) => write!(f, "deck {} {}", p(*player), spaced(ids)),
            Event::Shuffle(player, ids) => write!(f, "shuffle {} {}", p(*player), spaced(ids)),
            Event::First(player) => write!(f, "first {}", p(*player)),
            Event::Active(player, id) => write!(f, "active {} {}", p(*player), id.0),
            Event::Bench(player, ids) => write!(f, "bench {} {}", p(*player), spaced(ids)),
            Event::Main(player, action) => write!(f, "main {} {action}", p(*player)),
            Event::DiscardEnergy(player, id) => {
                write!(f, "discard_energy {} {}", p(*player), id.0)
            }
            Event::Switch(player, pos) => write!(f, "switch {} {pos}", p(*player)),
            Event::Promote(player, pos) => write!(f, "promote {} {pos}", p(*player)),
            Event::Prizes(player, slots) => {
                let slots: Vec<String> = slots.iter().map(ToString::to_string).collect();
                write!(f, "prizes {} {}", p(*player), slots.join(" "))
            }
            Event::Pick(player, tokens) => write!(f, "pick {} {}", p(*player), tokens.join(" ")),
            Event::YesNo(player, yes) => {
                write!(
                    f,
                    "yesno {} {}",
                    p(*player),
                    if *yes { "yes" } else { "no" }
                )
            }
            Event::Order(player, ids) => write!(f, "order {} {}", p(*player), spaced(ids)),
            Event::DrawCount(player, count) => write!(f, "draw_count {} {count}", p(*player)),
            Event::Option(player, index) => write!(f, "option {} {index}", p(*player)),
            Event::Coin(face) => write!(f, "coin {}", coin(*face)),
            Event::LeftHand(player, ids) => write!(f, "left_hand {} {}", p(*player), spaced(ids)),
            Event::PutBack(player, ids) => write!(f, "put_back {} {}", p(*player), spaced(ids)),
            Event::Declare(player, choice) => optional(f, "declare", *player, *choice),
            Event::Second(player, choice) => optional(f, "second", *player, *choice),
            Event::PickAttack(player, choice) => optional(f, "pick_attack", *player, *choice),
            Event::End => write!(f, "end"),
        }
    }
}

fn optional(
    f: &mut fmt::Formatter<'_>,
    name: &str,
    player: PlayerId,
    choice: Option<Action>,
) -> fmt::Result {
    match choice {
        Some(action) => write!(f, "{name} {} {action}", p(player)),
        None => write!(f, "{name} {} done", p(player)),
    }
}

impl Event {
    /// 1 行の文字列。空のリストのあとに残る空白を除く。
    pub(crate) fn line(&self) -> String {
        self.to_string().trim_end().to_owned()
    }
}

/// プレイヤーの番号（0 か 1）。
pub(crate) fn p(player: PlayerId) -> u8 {
    match player {
        PlayerId::P0 => 0,
        PlayerId::P1 => 1,
    }
}

/// コインの面。オモテは `h`、ウラは `t`。
pub(crate) fn coin(face: CoinFace) -> &'static str {
    match face {
        CoinFace::Heads => "h",
        CoinFace::Tails => "t",
    }
}

fn spaced(ids: &[CardId]) -> String {
    let ids: Vec<String> = ids.iter().map(|id| id.0.to_string()).collect();
    ids.join(" ")
}

/// 選択肢の文字列を、並べて重複を除き `,` でつなぐ。空なら `-`。
///
/// C++ 版は同じカードの選択肢をまとめず、Rust 版はまとめるので、集合として比べる。
pub(crate) fn option_set(tokens: impl IntoIterator<Item = String>) -> String {
    let set: BTreeSet<String> = tokens.into_iter().collect();
    joined(set.into_iter().collect::<Vec<_>>().as_slice(), ",")
}

/// カード ID の並びを `,` でつなぐ。空なら `-`。
pub(crate) fn id_list(ids: &[CardId]) -> String {
    let ids: Vec<String> = ids.iter().map(|id| id.0.to_string()).collect();
    joined(&ids, ",")
}

/// 小さい順に並べた [`id_list`]。順に意味の無い領域（手札、トラッシュなど）に使う。
pub(crate) fn sorted_id_list(ids: &[CardId]) -> String {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    id_list(&ids)
}

/// `items` を `sep` でつなぐ。空なら `-`。
pub(crate) fn joined(items: &[String], sep: &str) -> String {
    if items.is_empty() {
        "-".to_owned()
    } else {
        items.join(sep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_written_as_single_lines() {
        let cases = [
            (Event::Game(3), "game 3"),
            (
                Event::Deck(PlayerId::P1, vec![CardId(5), CardId(7)]),
                "deck 1 5 7",
            ),
            (Event::Bench(PlayerId::P0, Vec::new()), "bench 0"),
            (
                Event::Main(PlayerId::P0, Action::Evolve(CardId(9), Pos::Bench(2))),
                "main 0 evolve:9:b2",
            ),
            (
                Event::Main(PlayerId::P1, Action::Attach(CardId(1), Pos::Active)),
                "main 1 attach:1:a",
            ),
            (
                Event::Main(PlayerId::P1, Action::Attack(AttackIndex(1))),
                "main 1 attack:1",
            ),
            (Event::Prizes(PlayerId::P1, vec![4, 0]), "prizes 1 4 0"),
            (Event::Promote(PlayerId::P0, Pos::Bench(0)), "promote 0 b0"),
            (
                Event::Main(PlayerId::P0, Action::Tool(CardId(8), Pos::Bench(1))),
                "main 0 tool:8:b1",
            ),
            (
                Event::Main(PlayerId::P1, Action::Ability(Pos::Active)),
                "main 1 ability:a",
            ),
            (Event::Main(PlayerId::P0, Action::Stadium), "main 0 stadium"),
            (
                Event::Main(PlayerId::P1, Action::DiscardFossil(Pos::Bench(2))),
                "main 1 discard:b2",
            ),
            (
                Event::Pick(PlayerId::P1, vec!["deck:5".into(), "ob0".into()]),
                "pick 1 deck:5 ob0",
            ),
            (Event::Pick(PlayerId::P0, Vec::new()), "pick 0"),
            (Event::YesNo(PlayerId::P0, false), "yesno 0 no"),
            (
                Event::Order(PlayerId::P1, vec![CardId(3), CardId(9)]),
                "order 1 3 9",
            ),
            (Event::DrawCount(PlayerId::P1, 2), "draw_count 1 2"),
            (Event::Option(PlayerId::P0, 1), "option 0 1"),
            (Event::Coin(CoinFace::Heads), "coin h"),
            (
                Event::LeftHand(PlayerId::P1, vec![CardId(4)]),
                "left_hand 1 4",
            ),
            (
                Event::PutBack(PlayerId::P0, vec![CardId(4), CardId(2)]),
                "put_back 0 4 2",
            ),
            (Event::End, "end"),
        ];
        for (event, line) in cases {
            assert_eq!(event.line(), line);
        }
    }

    #[test]
    fn option_set_sorts_and_deduplicates() {
        let tokens = ["end", "play:3", "attach:1:a", "play:3"].map(String::from);
        assert_eq!(option_set(tokens), "attach:1:a,end,play:3");
        assert_eq!(option_set(Vec::new()), "-");
    }

    #[test]
    fn id_lists_keep_or_sort_the_order() {
        let ids = [CardId(30), CardId(4), CardId(30)];
        assert_eq!(id_list(&ids), "30,4,30");
        assert_eq!(sorted_id_list(&ids), "4,30,30");
        assert_eq!(id_list(&[]), "-");
    }
}

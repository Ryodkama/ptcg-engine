//! 審判（サーバー）と画面が、JSON だけをやり取りする対戦の例。画面は `screen.rs` にあり、対戦の状態を持たない。
//!
//! - `cargo run -p ptcg-api --example json_table`: 人とコンピューターの対戦
//! - `cargo run -p ptcg-api --example json_table two`: 2 人の対戦。画面は 1 人ずつ別に持つ
//!
//! カードは架空のもの（`cards.json`）。使える入力は `help` で出る。

mod screen;

use std::error::Error;
use std::fs;
use std::io::{self, BufRead, Write};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use ptcg_api::{Answer, CardId, End, ForfeitReason, Game, GameSetup, PlayerId, Waiting};
use ptcg_cards::CardDb;
use screen::Screen;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// 遊ぶカード。両者が同じデッキを使う。
const DECK: [(usize, u32); 7] = [
    (12, 1),   // ヒノコグマ
    (8, 2),    // ヒグマロン
    (8, 4),    // マルトリ
    (22, 101), // 基本炎エネルギー
    (4, 201),  // よびこのふえ
    (3, 202),  // 旅の先生
    (3, 203),  // ひきかえのボール
];

const HELP: &str = "\
3       3 番を選んで確定する。3.2 なら、同じカードの 2 枚目を使う
3 1 1   続けて選び、まとめて確定する
+3      選ぶだけで、確定しない
-1      選んだうちの 1 つ目を外す
ok      選んだものを確定する
to 3    3 番のカードを置ける場所を見る
give up 投了する
save <ファイル>  load <ファイル>";

type Failure = Box<dyn Error>;

/// 画面からの頼み。
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Request {
    /// `from` 番目からの出来事と、今の様子。
    View {
        from: usize,
    },
    Preview(Answer),
    Answer(Answer),
    Concede,
}

/// 審判。すべての情報を持ち、画面とは JSON だけをやり取りする。
struct Server {
    db: Arc<CardDb>,
    game: Game,
}

impl Server {
    fn new(seed: [u8; 32]) -> Result<Self, Failure> {
        let db = Arc::new(CardDb::from_json(include_str!("cards.json"))?);
        let deck: Vec<CardId> = DECK
            .iter()
            .flat_map(|&(count, id)| std::iter::repeat_n(CardId(id), count))
            .collect();
        let catalog = Arc::clone(&db);
        let game = Game::new(catalog, GameSetup::new([deck.clone(), deck], seed))?;
        Ok(Self { db, game })
    }

    /// `player` の画面からの頼みに答える。通信では、つないできたのが誰かを、ここまでに確かめておく。
    fn handle(&mut self, player: PlayerId, request: &str) -> String {
        let reply = match serde_json::from_str(request) {
            Err(error) => json!({ "bad_request": error.to_string() }),
            Ok(Request::View { from }) => json!({ "ok": self.game.view(player, from) }),
            Ok(Request::Preview(answer)) => match self.game.preview(player, &answer) {
                Ok(preview) => json!({ "ok": preview }),
                Err(error) => json!({ "refused": error }),
            },
            Ok(Request::Answer(answer)) => match self.game.apply(player, &answer) {
                Ok(()) => json!({ "ok": null }),
                Err(error) => json!({ "refused": error }),
            },
            Ok(Request::Concede) => {
                json!({ "ok": self.game.forfeit(player, ForfeitReason::Conceded) })
            }
        };
        reply.to_string()
    }
}

fn main() -> Result<(), Failure> {
    let two = std::env::args().nth(1).is_some_and(|mode| mode == "two");
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let mut seed = [0; 32];
    for (to, from) in seed.iter_mut().zip(nanos.to_le_bytes()) {
        *to = from;
    }
    let mut server = Server::new(seed)?;
    let human = [true, two];
    play(
        &mut server,
        human,
        io::stdin().lock(),
        &mut io::stdout().lock(),
    )?;
    Ok(())
}

/// 対戦の終わりか、入力の終わりまで進める。終わっていれば結果を返す。`human` でない席は
/// コンピューターが答える。
fn play(
    server: &mut Server,
    human: [bool; 2],
    input: impl BufRead,
    out: &mut impl Write,
) -> Result<Option<End>, Failure> {
    let mut screens = PlayerId::ALL.map(Screen::new);
    let mut lines = input.lines();
    loop {
        for (screen, human) in screens.iter_mut().zip(human) {
            let events = screen.refresh(server)?;
            if human {
                for event in events {
                    writeln!(out, "[{:?}] {event}", screen.me())?;
                }
            }
        }
        let player = match server.game.waiting() {
            Waiting::Decision(player) => player,
            Waiting::Finished(end) => {
                writeln!(out, "結果: {end:?}")?;
                return Ok(Some(end));
            }
            Waiting::Chance(_) => return Err("コインはエンジンが投げる".into()),
        };
        let seats = screens.iter_mut().zip(human);
        for (screen, human) in seats.filter(|(screen, _)| screen.me() == player) {
            if !human {
                screen.play_as_computer(server)?;
                continue;
            }
            write!(out, "{}[{player:?}] > ", screen.show(&server.db))?;
            out.flush()?;
            let Some(line) = lines.next().transpose()? else {
                return Ok(None);
            };
            match command(server, screen, line.trim()) {
                Ok(message) => writeln!(out, "{message}")?,
                Err(error) => writeln!(out, "できない: {error}")?,
            }
        }
    }
}

/// 入力された 1 行を行う。
fn command(server: &mut Server, screen: &mut Screen, line: &str) -> Result<String, Failure> {
    if let Some(path) = line.strip_prefix("save ") {
        fs::write(path, server.game.save()?)?;
        return Ok("保存した".to_owned());
    }
    if let Some(path) = line.strip_prefix("load ") {
        let catalog = Arc::clone(&server.db);
        server.game = Game::restore(catalog, &fs::read(path)?)?;
        return Ok("再開した".to_owned());
    }
    if let Some(word) = line.strip_prefix("to ") {
        let targets = screen.targets(server, word)?;
        return Ok(format!("置ける場所（カードの番号）: {targets:?}"));
    }
    if let Some(word) = line.strip_prefix('+') {
        screen.pick(server, word)?;
        return Ok(String::new());
    }
    if let Some(number) = line.strip_prefix('-') {
        screen.unpick(server, number.parse()?)?;
        return Ok(String::new());
    }
    match line {
        "help" => return Ok(HELP.to_owned()),
        "give up" => {
            ask(server, screen.me(), &Request::Concede)?;
        }
        "ok" => screen.commit(server)?,
        "" => return Err("番号か help を入れる".into()),
        numbers => screen.pick_all(server, numbers)?,
    }
    Ok(String::new())
}

/// 頼みを JSON にして送り、受け取った JSON を読む。断られたら、理由をエラーにする。
fn ask(server: &mut Server, me: PlayerId, request: &Request) -> Result<Value, Failure> {
    let mut reply: Value =
        serde_json::from_str(&server.handle(me, &serde_json::to_string(request)?))?;
    match reply.get_mut("ok") {
        Some(value) => Ok(value.take()),
        None => Err(reply.to_string().into()),
    }
}

#[cfg(test)]
mod tests;

use super::*;

fn server(seed: u8) -> Server {
    Server::new([seed; 32]).unwrap()
}

fn run(seed: u8, human: [bool; 2], input: &str) -> (Option<End>, String) {
    let mut out = Vec::new();
    let end = play(&mut server(seed), human, input.as_bytes(), &mut out).unwrap();
    (end, String::from_utf8(out).unwrap())
}

/// いつも 1 番の行動を選ぶ人。
fn first_choices() -> String {
    "1\n".repeat(3000)
}

#[test]
fn games_reach_the_end_through_json_alone() {
    for human in [[true, false], [true, true]] {
        for seed in 0..3 {
            let (end, out) = run(seed, human, &first_choices());
            assert!(
                matches!(end, Some(End::Win(_) | End::Draw)),
                "{seed} {end:?}"
            );
            assert!(!out.contains("できない"), "{out}");
        }
    }
}

/// 画面に出る行のうち、`wanted` を含むもの。
fn lines<'a>(shown: &'a str, wanted: &'a str) -> impl DoubleEndedIterator<Item = &'a str> {
    shown.lines().filter(move |line| line.contains(wanted))
}

/// `screen` に、`wanted` を含む選択肢が出るまで進め、その番号を返す。
fn until(server: &mut Server, screen: &mut Screen, wanted: &str) -> String {
    let mut rival = Screen::new(screen.me().opponent());
    for _ in 0..300 {
        screen.refresh(server).unwrap();
        rival.refresh(server).unwrap();
        if server.game.waiting() == Waiting::Decision(rival.me()) {
            rival.play_as_computer(server).unwrap();
            continue;
        }
        let shown = screen.show(&server.db);
        if let Some(line) = lines(&shown, wanted).next() {
            return line.split_once(':').unwrap().0.to_owned();
        }
        screen.play_as_computer(server).unwrap();
    }
    panic!("{wanted} が出ない");
}

/// 途中で選んだ 1 枚を外しても、あとから選んだものが残り、確定するまで対戦は変わらない。
#[test]
fn a_pick_can_be_taken_back_and_the_rest_stays() {
    let mut server = server(1);
    let mut screen = Screen::new(PlayerId::P0);
    let ball = until(&mut server, &mut screen, "Play ひきかえのボール");
    let before = server.game.clone();
    let picked = |screen: &Screen, db: &CardDb| {
        let shown = screen.show(db);
        let picked = lines(&shown, "選んだもの").map(|line| line.split_once(": ").unwrap().1);
        picked.map(str::to_owned).collect::<Vec<_>>()
    };
    screen.pick(&mut server, &ball).unwrap();
    screen.pick(&mut server, "1").unwrap();
    let options = lines(&screen.show(&server.db), "通り").count();
    assert!(options > 1);
    screen.pick(&mut server, &options.to_string()).unwrap();
    let all = picked(&screen, &server.db);
    assert_eq!(all.len(), 3);
    // 2 枚とも選んだので、続きは確定しないと見えない。
    assert_eq!(lines(&screen.show(&server.db), "通り").count(), 0);
    screen.unpick(&mut server, 2).unwrap();
    assert_eq!(picked(&screen, &server.db), [&*all[0], &*all[2]]);
    assert!(screen.unpick(&mut server, 3).is_err());
    assert_eq!(server.game, before);
    screen.pick(&mut server, "1").unwrap();
    screen.commit(&mut server).unwrap();
    assert_ne!(server.game, before);
}

#[test]
fn a_dragged_energy_can_go_to_each_pokemon() {
    let mut server = server(2);
    let mut screen = Screen::new(PlayerId::P0);
    let number = until(&mut server, &mut screen, "Attach");
    let before = server.game.clone();
    let targets = screen.targets(&mut server, &number).unwrap();
    let view = ask(&mut server, PlayerId::P0, &Request::View { from: 0 }).unwrap();
    let own = &view["observation"]["players"][0];
    let mut pokemon = vec![own["active"]["card"]["idx"].clone()];
    let bench = own["bench"].as_array().unwrap().iter();
    pokemon.extend(bench.map(|pokemon| pokemon["card"]["idx"].clone()));
    assert_eq!(targets, pokemon);
    assert_eq!(server.game, before);
}

/// 対象を選ぶ前に新しいことが分かるカードは、直接は置けない。
#[test]
fn a_card_that_draws_has_no_place_to_go() {
    let mut server = server(3);
    let mut screen = Screen::new(PlayerId::P0);
    let number = until(&mut server, &mut screen, "Play 旅の先生");
    let targets = screen.targets(&mut server, &number).unwrap();
    assert!(targets.is_empty(), "{targets:?}");
}

#[test]
fn bad_requests_are_refused_without_changing_the_game() {
    let mut server = server(1);
    let before = server.game.clone();
    for request in [
        "",
        "{}",
        r#"{"answer": {"format": 1}}"#,
        r#"{"cheat": null}"#,
    ] {
        let reply = server.handle(PlayerId::P0, request);
        assert!(reply.starts_with(r#"{"bad_request":"#), "{reply}");
    }
    let old = r#"{"answer": {"format": 11, "revision": 99, "choices": ["EndTurn"]}}"#;
    let reply = server.handle(PlayerId::P0, old);
    let stale = r#"{"refused":{"index":0,"reason":{"Stale":{"current":0}}}}"#;
    assert_eq!(reply, stale);
    assert_eq!(server.game, before);
}

#[test]
fn a_player_can_give_up() {
    let (end, _) = run(1, [true, true], "give up\n");
    let Some(End::Forfeit { reason, .. }) = end else {
        panic!("{end:?}");
    };
    assert_eq!(reason, ForfeitReason::Conceded);
}

#[test]
fn a_saved_game_can_be_loaded_again() {
    let name = format!("ptcg-api-example-{}.json", std::process::id());
    let path = std::env::temp_dir().join(name);
    let path = path.to_str().unwrap();
    let moves = first_choices();
    let (end, _) = run(3, [true, false], &moves);
    let input = format!("1\n1\nsave {path}\n1\n1\nload {path}\n{moves}");
    let (again, out) = run(3, [true, false], &input);
    fs::remove_file(path).unwrap();
    assert!(out.contains("保存した") && out.contains("再開した"));
    assert_eq!(again, end);
}

//! `include/ptcg.h` が、実装の関数、構造体、定数と合うかを確かめる。

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "テストだけで使う関数にも許す"
)]

use ptcg_ffi::{Code, EndCode, WaitingCode};

const HEADER: &str = include_str!("../include/ptcg.h");
const SOURCES: [&str; 8] = [
    include_str!("../src/lib.rs"),
    include_str!("../src/error.rs"),
    include_str!("../src/memory.rs"),
    include_str!("../src/handle.rs"),
    include_str!("../src/cards.rs"),
    include_str!("../src/game.rs"),
    include_str!("../src/info.rs"),
    include_str!("../src/state.rs"),
];

/// `/* */` を除き、空白を 1 つにそろえる。
fn header_code() -> String {
    let mut code = String::new();
    for (index, part) in HEADER.split("/*").enumerate() {
        code.push_str(match index {
            0 => part,
            _ => part.split_once("*/").unwrap().1,
        });
    }
    code.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Rust の型に当たる C の型。
fn c_type(rust: &str) -> &'static str {
    match rust {
        "i32" => "int32_t ",
        "u32" => "uint32_t ",
        "u64" => "uint64_t ",
        "usize" => "size_t ",
        "*const c_char" => "const char *",
        "*const u8" => "const uint8_t *",
        "*const u32" => "const uint32_t *",
        "*mut i32" => "int32_t *",
        "*mut u64" => "uint64_t *",
        "*mut Buffer" => "ptcg_buffer *",
        "*mut Status" => "ptcg_status *",
        other => panic!("ヘッダーでの型を決めていない: {other}"),
    }
}

fn c_fields(rust: &str, separator: &str) -> String {
    let fields = rust.split(',').map(str::trim).filter(|f| !f.is_empty());
    let fields = fields.map(|field| {
        let (name, ty) = field.split_once(": ").unwrap();
        format!("{}{name}", c_type(ty))
    });
    fields.collect::<Vec<_>>().join(separator)
}

/// 実装の関数を、C の宣言にしたもの。
fn declarations() -> Vec<String> {
    let exports = SOURCES.iter().flat_map(|source| {
        assert_eq!(
            source.matches("#[unsafe(no_mangle)]").count(),
            source.matches("extern \"C\" fn ").count()
        );
        source.split("extern \"C\" fn ").skip(1)
    });
    let declarations = exports.map(|text| {
        let (name, rest) = text.split_once('(').unwrap();
        let (arguments, rest) = rest.split_once(')').unwrap();
        let result = rest.trim().strip_prefix("-> ").unwrap();
        let result = c_type(result.split_once(" {").unwrap().0);
        let arguments = match c_fields(arguments, ", ") {
            none if none.is_empty() => "void".to_owned(),
            some => some,
        };
        format!("{result}{name}({arguments});")
    });
    let mut declarations: Vec<_> = declarations.collect();
    declarations.sort();
    declarations
}

#[test]
fn functions_match_the_header() {
    let code = header_code();
    let declared = code.split(';').filter(|text| text.contains('('));
    let mut declared: Vec<_> = declared.map(|text| format!("{};", text.trim())).collect();
    declared.sort();
    assert_eq!(declared, declarations());
}

#[test]
fn structs_match_the_header() {
    for (name, source, rust) in [
        ("ptcg_buffer", include_str!("../src/memory.rs"), "Buffer"),
        ("ptcg_status", include_str!("../src/status.rs"), "Status"),
    ] {
        let start = format!("#[repr(C)]\npub struct {rust} {{\n");
        let (_, rest) = source.split_once(&start).unwrap();
        let (body, _) = rest.split_once('}').unwrap();
        let fields = body.lines().map(str::trim);
        let fields: Vec<_> = fields
            .filter_map(|line| line.strip_prefix("pub "))
            .collect();
        let fields = c_fields(&fields.concat(), "; ");
        let expected = format!("typedef struct {name} {{ {fields}; }} {name};");
        assert!(header_code().contains(&expected), "{expected}");
    }
}

#[test]
fn constants_match_the_header() {
    let version = i32::try_from(ptcg_ffi::ptcg_abi_version()).unwrap();
    let mut expected = vec![
        ("ABI_VERSION", version),
        ("OK", 0),
        ("ERROR_ARGUMENT", Code::Argument as i32),
        ("ERROR_HANDLE", Code::Handle as i32),
        ("ERROR_DATA", Code::Data as i32),
        ("ERROR_DECK", Code::Deck as i32),
        ("ERROR_REFUSED", Code::Refused as i32),
        ("ERROR_ASSUMPTION", Code::Assumption as i32),
        ("ERROR_INTERNAL", Code::Internal as i32),
        ("WAITING_DECISION", WaitingCode::Decision as i32),
        ("WAITING_CHANCE", WaitingCode::Chance as i32),
        ("WAITING_FINISHED", WaitingCode::Finished as i32),
        ("END_WIN", EndCode::Win as i32),
        ("END_DRAW", EndCode::Draw as i32),
        ("END_FORFEIT", EndCode::Forfeit as i32),
        ("END_LIMIT_REACHED", EndCode::LimitReached as i32),
        ("END_FAULT", EndCode::Fault as i32),
        // この 5 つの値は、game.rs のテストで働きを確かめる。
        ("FORFEIT_CONCEDED", 0),
        ("FORFEIT_TIME_OUT", 1),
        ("FORFEIT_OTHER", 2),
        ("COIN_HEADS", 0),
        ("COIN_TAILS", 1),
    ];
    let mut defined: Vec<(&str, i32)> = HEADER
        .lines()
        .filter_map(|line| line.strip_prefix("#define PTCG_")?.split_once(' '))
        .map(|(name, value)| (name, value.parse().unwrap()))
        .collect();
    expected.sort_unstable();
    defined.sort_unstable();
    assert_eq!(defined, expected);
}

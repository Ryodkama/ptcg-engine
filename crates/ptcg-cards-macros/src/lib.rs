//! `ptcg-cards` のテストで使う属性（docs/design-cards.md 6 章）。
//!
//! 依存を増やさないよう、`syn` などは使わずにトークンを直接読む。

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

/// 効果文の登録のテスト。`#[effect_test("効果文")]` を `fn` に付ける。
///
/// 関数を `#[test]` にし、最初に効果文が登録に当てはまることを確かめる
/// （`crate::testing::assert_registered`）。テストの無い登録は、`ptcg-cards` のテストが
/// ソースのこの属性を読んで見つけるので、効果文は `\` での改行のほかはエスケープを使わない
/// 文字列で書く。
#[proc_macro_attribute]
pub fn effect_test(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut args = attr.into_iter();
    let text = match (args.next(), args.next()) {
        (Some(TokenTree::Literal(text)), None) if text.to_string().starts_with('"') => text,
        _ => {
            return compile_error("#[effect_test(\"効果文\")] のように、効果文の文字列を 1 つ書く");
        }
    };
    let mut tokens: Vec<TokenTree> = item.into_iter().collect();
    let is_fn = tokens
        .iter()
        .any(|t| matches!(t, TokenTree::Ident(keyword) if keyword.to_string() == "fn"));
    let body = match tokens.pop() {
        Some(TokenTree::Group(body)) if is_fn && body.delimiter() == Delimiter::Brace => body,
        _ => return compile_error("#[effect_test] は関数に付ける"),
    };
    let Ok(check) = format!("crate::testing::assert_registered({text});").parse::<TokenStream>()
    else {
        return compile_error("#[effect_test] の展開に失敗した");
    };
    let mut new_body = check;
    new_body.extend(body.stream());
    let mut out = TokenStream::new();
    out.extend([
        TokenTree::Punct(Punct::new('#', Spacing::Alone)),
        TokenTree::Group(Group::new(
            Delimiter::Bracket,
            TokenStream::from(TokenTree::Ident(Ident::new("test", Span::call_site()))),
        )),
    ]);
    out.extend(tokens);
    out.extend([TokenTree::Group(Group::new(Delimiter::Brace, new_body))]);
    out
}

/// `compile_error!("message");`
fn compile_error(message: &str) -> TokenStream {
    TokenStream::from_iter([
        TokenTree::Ident(Ident::new("compile_error", Span::call_site())),
        TokenTree::Punct(Punct::new('!', Spacing::Alone)),
        TokenTree::Group(Group::new(
            Delimiter::Parenthesis,
            TokenStream::from(TokenTree::Literal(Literal::string(message))),
        )),
        TokenTree::Punct(Punct::new(';', Spacing::Alone)),
    ])
}

//! 「ロケット団のポケモン」のような、ポケモンの持ち主。
//!
//! 名前に「ロケット団の」とつくポケモンが「ロケット団のポケモン」（公式 Q&A、ロケット団エネルギーと
//! ロケット団のミミッキュGX）。トレーナーズは名前が同じ形でも含まない。

use ptcg_engine::OwnerId;

/// 効果文が指す持ち主。並び順が [`OwnerId`] で、保存した対戦にも残るので、足すときは最後に足す。
pub const OWNERS: [&str; 15] = [
    "ロケット団",
    "N",
    "ホップ",
    "シロナ",
    "ヒビキ",
    "ナンジャモ",
    "カスミ",
    "リーリエ",
    "マリィ",
    "ダイゴ",
    "エリカ",
    "ペパー",
    "アオキ",
    "マグマ団",
    "アクア団",
];

/// 持ち主 `owner` の ID。[`OWNERS`] に無ければ `None`。
#[must_use]
pub fn owner_id(owner: &str) -> Option<OwnerId> {
    let index = OWNERS.iter().position(|&known| known == owner)?;
    u16::try_from(index).ok().map(OwnerId)
}

/// 名前が `pokemon` のポケモンの持ち主。効果文が指さない持ち主と、持ち主の無いポケモンは `None`。
#[must_use]
pub fn owner_of(pokemon: &str) -> Option<OwnerId> {
    OWNERS
        .into_iter()
        .find(|owner| {
            pokemon
                .strip_prefix(owner)
                .is_some_and(|rest| rest.starts_with('の'))
        })
        .and_then(owner_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 「名前に「ロケット団の」とつくポケモンは、「ロケット団のポケモン」としてあつかいます」
    /// （公式 Q&A）。「ボスごっこピカチュウ ロケット団」は含まない（同）。
    #[test]
    fn owner_is_the_head_of_the_name() {
        let rocket = owner_id("ロケット団");
        assert!(rocket.is_some());
        assert_eq!(owner_of("ロケット団のニャース"), rocket);
        assert_eq!(owner_of("ロケット団のミミッキュGX"), rocket);
        assert_eq!(owner_of("Nのゾロアークex"), owner_id("N"));
        assert_ne!(owner_id("N"), rocket);
        for other in [
            "ボスごっこピカチュウ ロケット団",
            "ニャース",
            "アンノーン[N]",
            "オーガポン みどりのめん",
            "R団のミュウツーex",
            "ロケット団ごっこピカチュウ",
            "Nニャース",
            "わるいロケット団のニャース",
        ] {
            assert_eq!(owner_of(other), None, "{other}");
        }
    }

    /// 保存した対戦が別の持ち主を指さないように、値を変えない。
    #[test]
    fn owner_ids_are_stable() {
        let known = [
            "ロケット団",
            "N",
            "ホップ",
            "シロナ",
            "ヒビキ",
            "ナンジャモ",
            "カスミ",
            "リーリエ",
            "マリィ",
            "ダイゴ",
            "エリカ",
            "ペパー",
            "アオキ",
            "マグマ団",
            "アクア団",
        ];
        assert_eq!(OWNERS[..known.len()], known);
        for (id, owner) in (0..).zip(known) {
            assert_eq!(owner_id(owner), Some(OwnerId(id)), "{owner}");
        }
        assert_eq!(owner_id("ギンガ団"), None);
    }
}

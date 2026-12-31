//! 効果の条件に使う、これまでに起きたことの記録（上級ガイド p.55〜56、63〜65）。
//!
//! 「きぜつしていたなら」「ベンチから出ていたなら」「回復していたなら」は効果ではないので、
//! ベンチにもどって受けていた効果がなくなっても判定できる。何回起きても 1 度だけ数える。進化すると、
//! 進化する前にベンチから出たことと回復したことは数えない（[`History::forget`]）。
//! 記録するのは条件の判定に要るものだけで、出来事の列（`event`）とは別に持つ。
//! 出来事は作らない設定にできるが、条件の判定は設定にかかわらず同じにするため。
//! 「進化していたなら」は、場のポケモンが持つ進化した番から求めるので、ここでは持たない。

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::applied::Phase;
use crate::catalog::EnergyType;
use crate::damage::DamageCounters;
use crate::ids::{AttackIndex, CardId, CardIdx, PlayerId, PokemonId};
use crate::knockout::AttackKnockOut;
use crate::turn::TurnInfo;

/// 場のポケモンに、この番に起きたこと。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Happening {
    /// ベンチからバトル場に出た（にげる、入れ替え、きぜつのあとに出す）。
    MovedFromBench,
    /// バトル場からにげた。効果で入れ替わったときは数えない（公式 Q&A のスカタンクV とポケモンいれかえ）。
    Retreated,
    /// HP を回復した。ダメカンを 1 個（10）以上取り除いたときだけ（上級ガイド p.65）。
    Healed,
    /// 手札から「ポケモンのどうぐ」をつけた。
    ToolAttachedFromHand,
    /// このカードの効果で、ワザのコインを投げなおした。
    CoinsReflipped(CardIdx),
    /// この番は、もうワザのコインを投げなおせなくなった。
    NoMoreReflips,
    /// 使ったワザのダメージや効果で持ち主が投げたコインに、ウラが出た。投げなおしたら、あとの結果で決める。
    AttackCoinTails,
}

impl Happening {
    /// 「前の相手の番に」の条件に使うので、次の番まで残すか。
    fn is_read_next_turn(self) -> bool {
        match self {
            Happening::MovedFromBench | Happening::Retreated => true,
            Happening::Healed
            | Happening::ToolAttachedFromHand
            | Happening::CoinsReflipped(_)
            | Happening::NoMoreReflips
            | Happening::AttackCoinTails => false,
        }
    }
}

/// 場のポケモン 1 匹に、ある番に起きたこと。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    turn: NonZeroU32,
    pokemon: PokemonId,
    happening: Happening,
}

/// これまでに起きたことの記録。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct History {
    /// プレイヤー 0 と 1 のポケモンが、きぜつした番。新しいほうから 2 つ。今の番にきぜつしても、
    /// 前の番のきぜつを判定できるように 2 つ持つ。
    knocked_out: [[Option<NonZeroU32>; 2]; 2],
    /// 今の番に起きたことと、前の番に起きて今の番の条件に使うもの。古い記録は、次に記録するときに捨てる。
    records: Vec<Record>,
    /// プレイヤー 0 と 1 が、最後にワザを使った番と、使ったポケモンとワザ。ワザを使ったことに
    /// ならなかった宣言は数えない（上級ガイド p.39）。
    attacks: [Option<UsedAttack>; 2],
    /// ワザを 2 回連続で使ったプレイヤーの、`attacks` と同じ番に先に使ったワザ。使った順。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    earlier_attacks: Vec<(PlayerId, UsedAttack)>,
    /// プレイヤー 0 と 1 の、「対戦中、1回しかはたらかない」効果が働いたカード。名前が同じカードは、1 枚だけ
    /// 記録する。
    #[serde(default)]
    once_per_game: [Vec<CardId>; 2],
    /// 今の番と前の番にきぜつしたポケモン。
    #[serde(default)]
    knock_outs: Vec<KnockOutRecord>,
    /// 今の番に、手札から出して使ったトレーナーズ。前の番の記録は、次に記録するときに捨てる。
    #[serde(default)]
    played: Vec<Played>,
    /// 今の番と前の番に、場のポケモンが相手のワザで受けたダメージ。
    #[serde(default)]
    attack_damage: Vec<AttackDamageTaken>,
    /// 今の番と前の番に、プレイヤーがとったサイド。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    prizes_taken: Vec<PrizesTaken>,
    /// プレイヤー 0 と 1 が、VSTAR パワーを使ったか。ワザ、特性、どうぐのものを合わせて、対戦中に 1 回だけ使える。
    #[serde(default, skip_serializing_if = "used_by_nobody")]
    vstar_power: [bool; 2],
    /// プレイヤー 0 と 1 が、GX ワザを使ったか。対戦中に 1 回だけ使える。
    #[serde(default, skip_serializing_if = "used_by_nobody")]
    gx_attack: [bool; 2],
}

/// VSTAR パワーか GX ワザを使ったプレイヤーがいないか。前の版と同じ保存データにするため。
fn used_by_nobody(used: &[bool; 2]) -> bool {
    *used == [false; 2]
}

/// ある番に、プレイヤーがとったサイドの枚数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct PrizesTaken {
    turn: NonZeroU32,
    player: PlayerId,
    count: u8,
}

/// ある番に、場のポケモンが相手のワザで受けたダメージの合計。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct AttackDamageTaken {
    turn: NonZeroU32,
    pokemon: PokemonId,
    /// 残り HP より多くても、受けたダメージのぶん。
    counters: DamageCounters,
    /// バトル場で受けたダメージがあるか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    in_active: bool,
}

/// ポケモン 1 匹が、番の中できぜつしたことの記録。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct KnockOutRecord {
    /// きぜつした番。
    pub(crate) turn: NonZeroU32,
    /// ポケモンの持ち主。
    pub(crate) owner: PlayerId,
    /// きぜつしたときの、いちばん上のカード。
    pub(crate) card: CardIdx,
    /// きぜつしたときのタイプ。タイプを足す効果を反映したもの。
    pub(crate) types: Vec<EnergyType>,
    /// ワザのダメージを受けてきぜつしたときの記録。
    pub(crate) attack: Option<AttackKnockOut>,
}

/// 手札から出して使ったトレーナーズ 1 枚。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Played {
    turn: NonZeroU32,
    player: PlayerId,
    card: CardIdx,
}

/// ワザを使ったことの記録。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct UsedAttack {
    /// 使った番。
    pub(crate) turn: NonZeroU32,
    /// 使ったポケモン。
    pub(crate) pokemon: PokemonId,
    /// 使ったワザ。
    pub(crate) attack: AttackIndex,
    /// 使ったときの、いちばん上のカード。前の版の保存データには無い。
    #[serde(default)]
    pub(crate) card: Option<CardIdx>,
    /// ほかのカードに書かれているワザなら、そのカード。
    #[serde(default)]
    pub(crate) of: Option<CardId>,
    /// その効果で、GX ワザを使ったか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) by_gx_effect: bool,
}

impl History {
    /// `player` の記録を、あとから足す。`knock_outs` と `attacks` は起きた順、`played` は今の番 `turn` の
    /// もの。
    pub(crate) fn restore_player(
        &mut self,
        turn: TurnInfo,
        player: PlayerId,
        knock_outs: Vec<KnockOutRecord>,
        played: Vec<CardIdx>,
        once_per_game: Vec<CardId>,
        mut attacks: Vec<UsedAttack>,
    ) {
        let attack = attacks.pop();
        for record in &knock_outs {
            let turns = self.knocked_out_mut(player);
            if turns[0] != Some(record.turn) {
                *turns = [Some(record.turn), turns[0]];
            }
        }
        self.knock_outs.extend(knock_outs);
        for card in played {
            self.record_played(Some(turn), player, card);
        }
        for card in once_per_game {
            self.record_once_per_game(player, card);
        }
        match player {
            PlayerId::P0 => self.attacks[0] = attack,
            PlayerId::P1 => self.attacks[1] = attack,
        }
        let earlier = attacks.into_iter().map(|used| (player, used));
        self.earlier_attacks.extend(earlier);
    }

    /// 今の番 `turn` に、`pokemon` に `happening` が起きたと記録する。準備の間と、どちらの番にも含まない
    /// ポケモンチェックでは記録しない。
    pub(crate) fn record(
        &mut self,
        turn: Option<TurnInfo>,
        pokemon: PokemonId,
        happening: Happening,
    ) {
        let turn = turn.filter(|turn| turn.phase() == Phase::Turn);
        let Some(turn) = turn.map(TurnInfo::number_nonzero) else {
            return;
        };
        self.records.retain(|record| {
            let ago = turn.get().saturating_sub(record.turn.get());
            ago == 0 || ago == 1 && record.happening.is_read_next_turn()
        });
        self.add_record(turn, pokemon, happening);
    }

    /// 番号が `turn` の番に、`pokemon` に `happening` が起きたと記録する。
    pub(crate) fn add_record(
        &mut self,
        turn: NonZeroU32,
        pokemon: PokemonId,
        happening: Happening,
    ) {
        let record = Record {
            turn,
            pokemon,
            happening,
        };
        if !self.records.contains(&record) {
            self.records.push(record);
        }
    }

    /// 今の番 `turn` の 1 つ前の番に、`pokemon` に `happening` が起きたか。
    pub(crate) fn happened_last_turn(
        &self,
        turn: Option<TurnInfo>,
        pokemon: PokemonId,
        happening: Happening,
    ) -> bool {
        let previous = turn.and_then(|turn| turn.number().checked_sub(1));
        self.records.iter().any(|record| {
            record.pokemon == pokemon
                && record.happening == happening
                && Some(record.turn.get()) == previous
        })
    }

    /// 進化した `pokemon` に起きたことを消す。進化する前にベンチから出たことと回復したことは、進化した
    /// ポケモンには数えない（公式 Q&A のれんげきウーラオスVMAX「しっぷうづき」、ラランテスex
    /// 「はつらつカッター」）。使ったワザのコインは、どうぐの効果が読むので残す。
    pub(crate) fn forget(&mut self, pokemon: PokemonId) {
        self.records.retain(|record| {
            record.pokemon != pokemon || record.happening == Happening::AttackCoinTails
        });
    }

    /// 今の番 `turn` に、`player` のポケモンがきぜつしたと記録する。準備の間は記録しない。
    pub(crate) fn record_knock_out(&mut self, turn: Option<TurnInfo>, player: PlayerId) {
        let Some(turn) = turn.map(TurnInfo::number_nonzero) else {
            return;
        };
        let turns = self.knocked_out_mut(player);
        if turns[0] != Some(turn) {
            *turns = [Some(turn), turns[0]];
        }
    }

    /// 今の番 `turn` に、`pokemon` が相手のワザで、ダメカン `counters` 個ぶんのダメージを受けたと記録する。
    /// `in_active` は、バトル場で受けたか。
    pub(crate) fn record_attack_damage(
        &mut self,
        turn: Option<TurnInfo>,
        pokemon: PokemonId,
        counters: DamageCounters,
        in_active: bool,
    ) {
        let Some(turn) = turn.map(TurnInfo::number_nonzero) else {
            return;
        };
        let oldest = turn.get().saturating_sub(1);
        self.attack_damage.retain(|old| old.turn.get() >= oldest);
        let mut known = self.attack_damage.iter_mut();
        match known.find(|old| old.turn == turn && old.pokemon == pokemon) {
            Some(old) => {
                old.counters = old.counters.saturating_add(counters);
                old.in_active |= in_active;
            }
            None => self.attack_damage.push(AttackDamageTaken {
                turn,
                pokemon,
                counters,
                in_active,
            }),
        }
    }

    /// [`History::attack_damage_taken`] が `counters` に、[`History::damaged_in_active`] が `in_active` になる記録を、あとから足す。相手の番がまだ無ければ、何もせず
    /// `false`。
    pub(crate) fn restore_attack_damage(
        &mut self,
        turn: TurnInfo,
        owner: PlayerId,
        pokemon: PokemonId,
        counters: DamageCounters,
        in_active: bool,
    ) -> bool {
        let Some(turn) = last_opponents_turn(turn, owner).and_then(NonZeroU32::new) else {
            return false;
        };
        self.attack_damage.push(AttackDamageTaken {
            turn,
            pokemon,
            counters,
            in_active,
        });
        true
    }

    /// 最後の相手の番（今が相手の番なら今の番、自分の番なら前の番）に、`owner` のポケモン `pokemon` が相手の
    /// ワザで受けたダメージぶんのダメカン。
    pub(crate) fn attack_damage_taken(
        &self,
        turn: Option<TurnInfo>,
        owner: PlayerId,
        pokemon: PokemonId,
    ) -> DamageCounters {
        self.damage_in_opponents_turn(turn, owner, pokemon)
            .map_or(DamageCounters::default(), |taken| taken.counters)
    }

    /// 最後の相手の番に、`owner` のポケモン `pokemon` が、バトル場で相手のワザのダメージを受けたか。
    pub(crate) fn damaged_in_active(
        &self,
        turn: Option<TurnInfo>,
        owner: PlayerId,
        pokemon: PokemonId,
    ) -> bool {
        self.damage_in_opponents_turn(turn, owner, pokemon)
            .is_some_and(|taken| taken.in_active)
    }

    fn damage_in_opponents_turn(
        &self,
        turn: Option<TurnInfo>,
        owner: PlayerId,
        pokemon: PokemonId,
    ) -> Option<&AttackDamageTaken> {
        let opponents = turn.and_then(|turn| last_opponents_turn(turn, owner));
        let mut taken = self.attack_damage.iter();
        taken.find(|taken| taken.pokemon == pokemon && Some(taken.turn.get()) == opponents)
    }

    /// 番 `turn` に、`player` がサイドを 1 枚とったと記録する。
    pub(crate) fn record_prize(&mut self, turn: TurnInfo, player: PlayerId) {
        let number = turn.number_nonzero();
        let oldest = number.get().saturating_sub(1);
        self.prizes_taken.retain(|old| old.turn.get() >= oldest);
        self.add_prizes(number, player, 1);
    }

    /// 番号が `number` の番に、`player` がサイドを `count` 枚とったと記録する。
    pub(crate) fn add_prizes(&mut self, number: NonZeroU32, player: PlayerId, count: u8) {
        let mut known = self.prizes_taken.iter_mut();
        match known.find(|old| old.turn == number && old.player == player) {
            Some(old) => old.count = old.count.saturating_add(count),
            None => self.prizes_taken.push(PrizesTaken {
                turn: number,
                player,
                count,
            }),
        }
    }

    /// 今の番 `turn` と 1 つ前の番に、`player` がサイドをとった番の数と枚数。古い順。
    pub(crate) fn recent_prizes_taken(
        &self,
        turn: Option<TurnInfo>,
        player: PlayerId,
    ) -> impl Iterator<Item = (NonZeroU32, u8)> + '_ {
        let oldest = turn.map_or(0, |turn| turn.number().saturating_sub(1));
        let taken = self.prizes_taken.iter();
        taken
            .filter(move |taken| taken.player == player && taken.turn.get() >= oldest)
            .map(|taken| (taken.turn, taken.count))
    }

    /// 今の番 `turn` の 1 つ前の番に、`player` がとったサイドの枚数。
    pub(crate) fn prizes_taken_last_turn(&self, turn: Option<TurnInfo>, player: PlayerId) -> u8 {
        let previous = turn.and_then(|turn| turn.number().checked_sub(1));
        let mut taken = self.prizes_taken.iter();
        taken
            .find(|taken| taken.player == player && Some(taken.turn.get()) == previous)
            .map_or(0, |taken| taken.count)
    }

    /// `player` の、「対戦中、1回しかはたらかない」効果が働いたカード。
    pub(crate) fn once_per_game(&self, player: PlayerId) -> &[CardId] {
        match player {
            PlayerId::P0 => &self.once_per_game[0],
            PlayerId::P1 => &self.once_per_game[1],
        }
    }

    /// `player` の `card` の、「対戦中、1回しかはたらかない」効果が働いたと記録する。
    pub(crate) fn record_once_per_game(&mut self, player: PlayerId, card: CardId) {
        match player {
            PlayerId::P0 => self.once_per_game[0].push(card),
            PlayerId::P1 => self.once_per_game[1].push(card),
        }
    }

    /// `player` が、この対戦で VSTAR パワーを使ったか。
    pub(crate) fn vstar_power_used(&self, player: PlayerId) -> bool {
        match player {
            PlayerId::P0 => self.vstar_power[0],
            PlayerId::P1 => self.vstar_power[1],
        }
    }

    /// `player` が VSTAR パワーを使ったと記録する。
    pub(crate) fn record_vstar_power(&mut self, player: PlayerId) {
        match player {
            PlayerId::P0 => self.vstar_power[0] = true,
            PlayerId::P1 => self.vstar_power[1] = true,
        }
    }

    /// `player` が、この対戦で GX ワザを使ったか。
    pub(crate) fn gx_attack_used(&self, player: PlayerId) -> bool {
        match player {
            PlayerId::P0 => self.gx_attack[0],
            PlayerId::P1 => self.gx_attack[1],
        }
    }

    /// `player` が GX ワザを使ったと記録する。
    pub(crate) fn record_gx_attack(&mut self, player: PlayerId) {
        match player {
            PlayerId::P0 => self.gx_attack[0] = true,
            PlayerId::P1 => self.gx_attack[1] = true,
        }
    }

    /// `player` が GX ワザを使った記録を消す。
    pub(crate) fn forget_gx_attack(&mut self, player: PlayerId) {
        match player {
            PlayerId::P0 => self.gx_attack[0] = false,
            PlayerId::P1 => self.gx_attack[1] = false,
        }
    }

    /// 番 `skipped` をとばすので、1 つ前の同じプレイヤーの番の記録を、その番のものにする。「前の相手の番」は、
    /// とばした番ではなく、行った番を指すため。
    pub(crate) fn move_to_skipped(&mut self, skipped: NonZeroU32) {
        let Some(moved) = skipped.get().checked_sub(2).and_then(NonZeroU32::new) else {
            return;
        };
        let shift = |turn: &mut NonZeroU32| {
            if *turn == moved {
                *turn = skipped;
            }
        };
        let Self {
            knocked_out,
            records,
            attacks,
            earlier_attacks,
            once_per_game: _,
            knock_outs,
            played: _,
            attack_damage,
            prizes_taken,
            vstar_power: _,
            gx_attack: _,
        } = self;
        for turns in knocked_out {
            turns.iter_mut().flatten().for_each(shift);
            // 新しい順にもどす。
            turns.sort_unstable_by(|a, b| b.cmp(a));
        }
        for record in records {
            shift(&mut record.turn);
        }
        let earlier_attacks = earlier_attacks.iter_mut().map(|(_, used)| used);
        for used in attacks.iter_mut().flatten().chain(earlier_attacks) {
            shift(&mut used.turn);
        }
        for record in knock_outs.iter_mut() {
            shift(&mut record.turn);
        }
        knock_outs.sort_by_key(|record| record.turn);
        for taken in attack_damage {
            shift(&mut taken.turn);
        }
        for taken in prizes_taken.iter_mut() {
            shift(&mut taken.turn);
        }
        prizes_taken.sort_by_key(|taken| taken.turn);
    }

    /// 記録の数。
    pub(crate) fn len(&self) -> usize {
        // 記録を足したときに、数え忘れないよう、すべて書き出す。
        let Self {
            knocked_out: _,
            records,
            attacks: _,
            earlier_attacks,
            once_per_game: [p0, p1],
            knock_outs,
            played,
            attack_damage,
            prizes_taken,
            vstar_power: _,
            gx_attack: _,
        } = self;
        let types = knock_outs.iter().map(|record| record.types.len());
        [records.len(), p0.len(), p1.len(), played.len()]
            .into_iter()
            .chain([knock_outs.len(), attack_damage.len(), prizes_taken.len()])
            .chain([earlier_attacks.len()])
            .chain(types)
            .fold(0, usize::saturating_add)
    }

    /// 記録が指すカード。どれも、両者が見たことがある。
    pub(crate) fn public_cards(&self) -> impl Iterator<Item = CardIdx> {
        // フィールドを足したときに、カードを指すかを決め忘れないよう、すべて書き出す。
        let Self {
            knocked_out: _,
            records: _,
            attacks,
            earlier_attacks,
            knock_outs,
            played,
            attack_damage: _,
            prizes_taken: _,
            vstar_power: _,
            gx_attack: _,
            // カードの種類だけで、どのカードかは指さない。
            once_per_game: _,
        } = self;
        let earlier_attacks = earlier_attacks.iter().map(|(_, used)| used);
        let attacks = attacks.iter().flatten().chain(earlier_attacks);
        let attacks = attacks.filter_map(|used| used.card);
        attacks
            .chain(knock_outs.iter().map(|record| record.card))
            .chain(played.iter().map(|played| played.card))
    }

    /// 今の番 `turn` と 1 つ前の番にきぜつした、`player` のポケモン。きぜつした順。
    pub(crate) fn recent_knock_outs(
        &self,
        turn: Option<TurnInfo>,
        player: PlayerId,
    ) -> impl Iterator<Item = &KnockOutRecord> {
        self.knock_outs.iter().filter(move |record| {
            let oldest = turn.map(|turn| turn.number().saturating_sub(1));
            record.owner == player && oldest.is_some_and(|oldest| record.turn.get() >= oldest)
        })
    }

    /// きぜつしたポケモンを記録する。前の番より古い記録は捨てる。
    pub(crate) fn record_knocked_out_pokemon(&mut self, record: KnockOutRecord) {
        let oldest = record.turn.get().saturating_sub(1);
        self.knock_outs.retain(|old| old.turn.get() >= oldest);
        self.knock_outs.push(record);
    }

    /// 今の番 `turn` の 1 つ前の番にきぜつした、`player` のポケモン。
    pub(crate) fn knock_outs_last_turn(
        &self,
        turn: Option<TurnInfo>,
        player: PlayerId,
    ) -> impl Iterator<Item = &KnockOutRecord> {
        let previous = turn.and_then(|turn| turn.number().checked_sub(1));
        self.knock_outs
            .iter()
            .filter(move |record| record.owner == player && Some(record.turn.get()) == previous)
    }

    /// 今の番 `turn` に、`player` が手札から `card` を出して使ったと記録する。
    pub(crate) fn record_played(
        &mut self,
        turn: Option<TurnInfo>,
        player: PlayerId,
        card: CardIdx,
    ) {
        let Some(turn) = turn.map(TurnInfo::number_nonzero) else {
            return;
        };
        self.played.retain(|played| played.turn == turn);
        self.played.push(Played { turn, player, card });
    }

    /// 今の番 `turn` に、`player` が手札から出して使ったトレーナーズ。
    pub(crate) fn played_this_turn(
        &self,
        turn: Option<TurnInfo>,
        player: PlayerId,
    ) -> impl Iterator<Item = CardIdx> {
        let turn = turn.map(TurnInfo::number_nonzero);
        self.played
            .iter()
            .filter(move |played| played.player == player && Some(played.turn) == turn)
            .map(|played| played.card)
    }

    /// 今の番 `turn` に、`pokemon` に起きたこと。
    pub(crate) fn happenings(
        &self,
        turn: Option<TurnInfo>,
        pokemon: PokemonId,
    ) -> impl Iterator<Item = Happening> + '_ {
        let turn = turn.map(TurnInfo::number_nonzero);
        self.records
            .iter()
            .filter(move |record| record.pokemon == pokemon && Some(record.turn) == turn)
            .map(|record| record.happening)
    }

    /// 今の番 `turn` に、どれかのポケモンに起きたこと。
    pub(crate) fn all_happenings(
        &self,
        turn: TurnInfo,
    ) -> impl Iterator<Item = Happening> + Clone + '_ {
        let turn = turn.number_nonzero();
        let records = self.records.iter();
        (records.filter(move |record| record.turn == turn)).map(|record| record.happening)
    }

    /// 今の番 `turn` に、`pokemon` に `happening` が起きたか。
    pub(crate) fn happened(
        &self,
        turn: Option<TurnInfo>,
        pokemon: PokemonId,
        happening: Happening,
    ) -> bool {
        let Some(turn) = turn.map(TurnInfo::number_nonzero) else {
            return false;
        };
        self.records.contains(&Record {
            turn,
            pokemon,
            happening,
        })
    }

    /// 今の番 `turn` の 1 つ前の番に、`player` のポケモンがきぜつしたか。
    /// 番の後のポケモンチェックできぜつしたときは、記録しないので数えない。
    pub(crate) fn knocked_out_last_turn(&self, turn: Option<TurnInfo>, player: PlayerId) -> bool {
        let previous = turn.and_then(|turn| turn.number().checked_sub(1));
        let turns = match player {
            PlayerId::P0 => self.knocked_out[0],
            PlayerId::P1 => self.knocked_out[1],
        };
        previous.is_some_and(|previous| {
            turns
                .iter()
                .any(|turn| turn.map(NonZeroU32::get) == Some(previous))
        })
    }

    /// 今の番 `turn` に、`player` の `pokemon` がワザ `attack` を使ったと記録する。
    pub(crate) fn record_attack(
        &mut self,
        turn: Option<TurnInfo>,
        player: PlayerId,
        pokemon: PokemonId,
        card: CardIdx,
        attack: AttackIndex,
        of: Option<CardId>,
    ) {
        let Some(turn) = turn.map(TurnInfo::number_nonzero) else {
            return;
        };
        let slot = match player {
            PlayerId::P0 => &mut self.attacks[0],
            PlayerId::P1 => &mut self.attacks[1],
        };
        let before = slot.replace(UsedAttack {
            turn,
            pokemon,
            attack,
            card: Some(card),
            of,
            by_gx_effect: false,
        });
        self.earlier_attacks
            .retain(|(user, used)| *user != player || used.turn == turn);
        if let Some(before) = before.filter(|before| before.turn == turn) {
            self.earlier_attacks.push((player, before));
        }
    }

    /// `player` が、[`History::last_attack`] と同じ番に先に使ったワザ。使った順。
    pub(crate) fn earlier_attacks(&self, player: PlayerId) -> impl Iterator<Item = UsedAttack> {
        let earlier = self.earlier_attacks.iter();
        earlier
            .filter(move |(user, _)| *user == player)
            .map(|&(_, used)| used)
    }

    /// 今の番 `turn` の 1 つ前の番に、`player` が使ったワザ。使った順。
    pub(crate) fn attacks_last_turn(
        &self,
        turn: Option<TurnInfo>,
        player: PlayerId,
    ) -> impl Iterator<Item = UsedAttack> {
        let previous = turn.and_then(|turn| turn.number().checked_sub(1));
        self.earlier_attacks(player)
            .chain(self.last_attack(player))
            .filter(move |used| Some(used.turn.get()) == previous)
    }

    /// `player` が最後に使ったワザの効果で、GX ワザを使ったと記録する。
    pub(crate) fn mark_gx_by_effect(&mut self, player: PlayerId) {
        let slot = match player {
            PlayerId::P0 => &mut self.attacks[0],
            PlayerId::P1 => &mut self.attacks[1],
        };
        if let Some(used) = slot {
            used.by_gx_effect = true;
        }
    }

    /// `player` が最後にワザを使ったことの記録。
    pub(crate) fn last_attack(&self, player: PlayerId) -> Option<UsedAttack> {
        match player {
            PlayerId::P0 => self.attacks[0],
            PlayerId::P1 => self.attacks[1],
        }
    }

    fn knocked_out_mut(&mut self, player: PlayerId) -> &mut [Option<NonZeroU32>; 2] {
        match player {
            PlayerId::P0 => &mut self.knocked_out[0],
            PlayerId::P1 => &mut self.knocked_out[1],
        }
    }
}

/// 今の番が `turn` のときの、`player` の最後の番の数。
pub(crate) fn last_own_turn(turn: TurnInfo, player: PlayerId) -> Option<NonZeroU32> {
    let back = u32::from(turn.player() != player);
    turn.number().checked_sub(back).and_then(NonZeroU32::new)
}

/// 今の番が `turn` のときの、`player` の相手の最後の番の数。
fn last_opponents_turn(turn: TurnInfo, player: PlayerId) -> Option<u32> {
    let back = u32::from(turn.player() == player);
    turn.number().checked_sub(back)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(number: u32) -> Option<TurnInfo> {
        NonZeroU32::new(number).map(|number| TurnInfo::nth(number, PlayerId::P0))
    }

    #[test]
    fn a_knock_out_this_turn_keeps_the_one_in_the_last_turn() {
        // 前の番にきぜつし、今の番にもきぜつしても、前の番にきぜつしていたことは変わらない
        // （上級ガイド p.55〜56）。
        let mut history = History::default();
        history.record_knock_out(turn(3), PlayerId::P0);
        history.record_knock_out(turn(4), PlayerId::P0);
        history.record_knock_out(turn(4), PlayerId::P0);
        assert!(history.knocked_out_last_turn(turn(4), PlayerId::P0));
        assert!(history.knocked_out_last_turn(turn(5), PlayerId::P0));
        assert!(!history.knocked_out_last_turn(turn(6), PlayerId::P0));
        assert!(!history.knocked_out_last_turn(turn(4), PlayerId::P1));
    }

    #[test]
    fn only_the_attacks_of_one_turn_are_kept() {
        let card = CardIdx(0);
        let mut history = History::default();
        let mut attack = |number, attack| {
            let attack = AttackIndex(attack);
            history.record_attack(turn(number), PlayerId::P0, PokemonId(0), card, attack, None);
            let of = |history: &History, now| -> Vec<u8> {
                let used = history.attacks_last_turn(turn(now), PlayerId::P0);
                used.map(|used| used.attack.0).collect()
            };
            [number + 1, number + 2].map(|now| of(&history, now))
        };
        assert_eq!(attack(3, 0), [vec![0], vec![]]);
        assert_eq!(attack(3, 1), [vec![0, 1], vec![]]);
        assert_eq!(attack(5, 1), [vec![1], vec![]]);
    }
}

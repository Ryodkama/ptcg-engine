//! 句の型：効果文の 1 文（または「〜なら、」のあとの 1 句）と、効果の木の部品の対応
//! （docs/design-cards.md 10.3）。
//!
//! 型の書き方は手で書く登録（`attack!`）と同じで、`{n}` などの値は [`Params`] から引く。
//! 組み立てだけが使う `{who}`、`{cards}`、`{count}` は [`crate::slot`] の表の言い回しに展開する。

use std::fmt;

use ptcg_cards::ParamError;
use ptcg_cards::parts::{
    AttackText, Params, also_damage, before_damage, bonus_damage, ignoring_effects, times_damage,
    without_weakness,
};
use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cmp, Cond, ContinuousEffect, DamageCondition, Destination,
    Duration, Effect, Expr, Flips, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup,
    Recipients, Selection, Target, TrainerKind, Var, Whose,
};

use crate::slot::{Count, SlotValue, Who};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// 句から作った部品。つなぎの規則が、種類ごとにワザの定義のどこに入れるかを決める。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Piece {
    /// 段階 5 の効果。「その後」や「オモテなら」で組み合わせられる。
    Effect(Effect),
    /// ダメージの量を決める部品（「このポケモンにも」「×」「ダメージ追加」）。
    /// `times_unit` は「×{n}ダメージ」の `{n}` で、ダメージの表記の数と同じでなければならない。
    Damage {
        /// 部品。
        parts: AttackText,
        /// 「×{n}ダメージ」の `{n}`。
        times_unit: Option<u16>,
        /// 相手のバトルポケモンにもダメージを与えうる句（「相手のポケモン1匹に、{n}ダメージ」）。
        /// 表記のダメージと二重にならないよう、ダメージの表記の無いワザにだけ使える。
        without_printed: bool,
    },
    /// ダメージの計算のしかたを変える部品（「弱点・抵抗力を計算しない」）。
    DamageRule(AttackText),
    /// 「{n}ダメージ追加」の量。条件（「〜なら、」「オモテなら、」）と組み合わせてだけ使う。
    Bonus(Expr),
    /// 「このワザは失敗」。条件と組み合わせてだけ使う。
    Fail,
}

/// 句の型から部品を作れなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    /// 型の値を引けない。
    Param(ParamError),
    /// 型には当てはまるが、この値や言い回しの組み合わせは扱えない。
    Unsupported(&'static str),
    /// 効果の中の変数が足りない。
    TooManyVars,
}

impl From<ParamError> for BuildError {
    fn from(error: ParamError) -> Self {
        BuildError::Param(error)
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::Param(error) => write!(f, "{error}"),
            BuildError::Unsupported(reason) => f.write_str(reason),
            BuildError::TooManyVars => f.write_str("効果の変数が足りない"),
        }
    }
}

/// 1 つの効果文の中で使う変数を、重ならないように振る。
#[derive(Debug)]
pub(crate) struct Vars(Option<u8>);

impl Default for Vars {
    fn default() -> Self {
        Self(Some(0))
    }
}

impl Vars {
    pub(crate) fn fresh(&mut self) -> Result<Var, BuildError> {
        let var = Var(self.0.ok_or(BuildError::TooManyVars)?);
        self.0 = var.0.checked_add(1);
        Ok(var)
    }
}

/// 型に当てはまった値。
#[derive(Debug, Clone)]
pub(crate) struct Bound {
    pub(crate) params: Params,
    pub(crate) slots: Vec<SlotValue>,
}

impl Bound {
    fn n(&self, index: usize) -> Result<u16, BuildError> {
        Ok(self.params.n(index)?)
    }

    fn slot(&self, index: usize) -> Result<&SlotValue, BuildError> {
        self.slots
            .get(index)
            .ok_or(BuildError::Unsupported("型に無い変数を引いた"))
    }

    /// `index` 番目の組み立てだけが使う変数を、`{who}` として引く。
    fn who(&self, index: usize) -> Result<Who, BuildError> {
        match self.slot(index)? {
            SlotValue::Who(who) => Ok(*who),
            SlotValue::Cards(_) | SlotValue::Count(_) => {
                Err(BuildError::Unsupported("{who} ではない変数を引いた"))
            }
        }
    }

    fn cards(&self, index: usize) -> Result<CardFilter, BuildError> {
        match self.slot(index)? {
            SlotValue::Cards(filter) => Ok(filter.clone()),
            SlotValue::Who(_) | SlotValue::Count(_) => {
                Err(BuildError::Unsupported("{cards} ではない変数を引いた"))
            }
        }
    }

    fn count(&self, index: usize) -> Result<Count, BuildError> {
        match self.slot(index)? {
            SlotValue::Count(count) => Ok(*count),
            SlotValue::Who(_) | SlotValue::Cards(_) => {
                Err(BuildError::Unsupported("{count} ではない変数を引いた"))
            }
        }
    }
}

/// 句のあとに続けなければならない、または続けてよい文。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Follow {
    /// 何も続かない。
    Nothing,
    /// 「そして山札を切る。」が続く。山札を見る句で、部品は山札を切るところまで含む。
    Shuffle,
    /// この注記（［］の中、または［］の無い同じ文）を続けてよい。
    Note(&'static str),
    /// この注記が続かなければならない。
    RequiredNote(&'static str),
}

/// 句の型。
pub(crate) struct Phrase {
    /// 型。`{n}` などの変数を含む。
    pub(crate) key: &'static str,
    /// 型の値から部品を作る。
    pub(crate) build: fn(&Bound, &mut Vars) -> Result<Piece, BuildError>,
    /// あとに続く文。
    pub(crate) follow: Follow,
}

impl fmt::Debug for Phrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Phrase").field("key", &self.key).finish()
    }
}

/// 条件の句の型（「〜なら、」の「〜」）。
pub(crate) struct Condition {
    /// 型。
    pub(crate) key: &'static str,
    /// 型の値から条件を作る。
    pub(crate) build: fn(&Bound) -> Result<Cond, BuildError>,
}

impl fmt::Debug for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Condition").field("key", &self.key).finish()
    }
}

/// 句の型の鍵を返す。照合の結果を表示するのに使う。
pub(crate) trait Keyed {
    fn key(&self) -> &'static str;
}

impl Keyed for Phrase {
    fn key(&self) -> &'static str {
        self.key
    }
}

impl Keyed for Condition {
    fn key(&self) -> &'static str {
        self.key
    }
}

/// 「その後、」のあとにだけ置ける句の型。どの山札かを前の文から読む。
pub(crate) const AFTER_THEN: &[&str] = &["山札を{n}枚引く。"];

/// ベンチへのダメージの注記。ベンチのポケモンには、もともと弱点・抵抗力を計算しない（上級ガイド p.22）。
pub(crate) const BENCH_NOTE: &str = "ベンチは弱点・抵抗力を計算しない。";
/// 相手のバトルポケモンを入れ替えるときの注記。
const OPPONENT_CHOOSES_NOTE: &str = "バトル場に出すポケモンは相手が選ぶ。";

fn effect(e: Effect) -> Result<Piece, BuildError> {
    Ok(Piece::Effect(e))
}

fn damage(parts: AttackText) -> Result<Piece, BuildError> {
    Ok(Piece::Damage {
        parts,
        times_unit: None,
        without_printed: false,
    })
}

/// ダメージの表記の無いワザだけの部品。
fn damage_without_printed(piece: Result<Piece, BuildError>) -> Result<Piece, BuildError> {
    match piece? {
        Piece::Damage {
            parts, times_unit, ..
        } => Ok(Piece::Damage {
            parts,
            times_unit,
            without_printed: true,
        }),
        other @ (Piece::Effect(_) | Piece::DamageRule(_) | Piece::Bonus(_) | Piece::Fail) => {
            Ok(other)
        }
    }
}

fn exactly(n: u16) -> Selection {
    Selection::Exactly(Expr::Const(n))
}

fn up_to(n: u16) -> Selection {
    Selection::UpTo(Expr::Const(n))
}

fn mul(count: Expr, n: u16) -> Expr {
    Expr::Mul(Box::new(count), Box::new(Expr::Const(n)))
}

fn continuous(target: Target, effect: ContinuousEffect, duration: Duration) -> Effect {
    Effect::ApplyContinuous {
        target,
        effect,
        duration,
    }
}

/// 対象に効果をかける。選ぶ指定なら、選んでからかける。
fn on_who(
    who: Who,
    filter: PokemonFilter,
    vars: &mut Vars,
    make: impl FnOnce(Target) -> Effect,
) -> Result<Effect, BuildError> {
    let (choose, target) = who.resolve(filter, vars.fresh()?);
    Ok(match choose {
        Some(choose) => Effect::seq([choose, make(target)]),
        None => make(target),
    })
}

/// 自分が `group` から `count` 匹を選び、それぞれに `amount` のダメージを与える。
fn damage_chosen(
    group: PokemonGroup,
    filter: PokemonFilter,
    count: u16,
    amount: u16,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    damage(
        before_damage(Effect::ChoosePokemon {
            chooser: YOU,
            from: group,
            filter,
            selection: exactly(count),
            store,
        })
        .and(also_damage(Target::Chosen(store), amount)),
    )
}

fn flip(count: Flips, vars: &mut Vars) -> Result<(Effect, Var), BuildError> {
    let store = vars.fresh()?;
    Ok((
        Effect::FlipCoins {
            flips: count,
            store,
        },
        store,
    ))
}

/// 自分の山札から `filter` のカードを選んで動かす句。山札を切るところまで含む。
fn search(
    p: &Bound,
    selection: Selection,
    to: Destination,
    revealed: bool,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let filter = p.cards(0)?;
    if to == Destination::Bench && filter != CardFilter::BasicPokemon {
        return Err(BuildError::Unsupported(
            "ベンチに出せるのはたねポケモンだけ",
        ));
    }
    let store = vars.fresh()?;
    effect(if revealed {
        Effect::search_deck_revealed(filter, selection, to, store)
    } else {
        Effect::search_deck(filter, selection, to, store)
    })
}

/// 自分のトラッシュから `filter` のカードを選んで手札に加える句。トラッシュは誰にも見えるので、
/// 「相手に見せて」は命令にしない。
fn take_from_discard(
    p: &Bound,
    selection: Selection,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    effect(Effect::take_cards(
        CardZone::Discard,
        p.cards(0)?,
        selection,
        Destination::Hand,
        vars.fresh()?,
    ))
}

/// エネルギーの種類だけを選べる `{cards}`。
fn energy_filter(p: &Bound) -> Result<CardFilter, BuildError> {
    let filter = p.cards(0)?;
    match filter {
        CardFilter::BasicEnergy | CardFilter::BasicEnergyOf(_) | CardFilter::EnergyOf(_) => {
            Ok(filter)
        }
        CardFilter::Any
        | CardFilter::Pokemon
        | CardFilter::BasicPokemon
        | CardFilter::PokemonOfStage(_)
        | CardFilter::HpAtMost(_)
        | CardFilter::PokemonOfType(_)
        | CardFilter::PokemonWithTag(_)
        | CardFilter::Trainer(_)
        | CardFilter::AnyTrainer
        | CardFilter::DifferentTypeFromPicked
        | CardFilter::AllOf(_)
        | CardFilter::AnyOf(_)
        | CardFilter::Not(_)
        | CardFilter::SkipsStage1 => Err(BuildError::Unsupported("つけられるのはエネルギーだけ")),
    }
}

/// `zone` から選んだエネルギーを、このポケモンにつける。
fn attach_to_this(
    zone: CardZone,
    p: &Bound,
    selection: Selection,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: CardSource::Zone { player: YOU, zone },
            filter: energy_filter(p)?,
            selection,
            store,
        },
        Effect::AttachEnergy {
            cards: store,
            to: Target::This,
        },
    ]))
}

/// `zone` から選んだエネルギーを、`to` のポケモンに好きなようにつける。つける先がいなければ選ばない。
fn attach_freely_from(
    zone: CardZone,
    p: &Bound,
    selection: Selection,
    to: PokemonGroup,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (chosen, one, pokemon) = (vars.fresh()?, vars.fresh()?, vars.fresh()?);
    Ok(Effect::when(
        Cond::has_pokemon(to, PokemonFilter::Any),
        Effect::seq([
            Effect::ChooseCards {
                chooser: YOU,
                from: CardSource::Zone { player: YOU, zone },
                filter: energy_filter(p)?,
                selection,
                store: chosen,
            },
            Effect::attach_freely(chosen, to, one, pokemon),
        ]),
    ))
}

/// 山札を見てから選ぶ句の部品。山札から選ぶので、そのあとに山札を切る。
fn shuffled(e: Effect) -> Effect {
    Effect::seq([e, Effect::ShuffleDeck { player: YOU }])
}

/// ワザの句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    // --- ダメージ（docs/design-effects.md 2.2。効果ではなくダメージ計算の一部） ---
    Phrase {
        key: "このポケモンにも{n}ダメージ。",
        build: |p, _| damage(also_damage(Target::This, p.n(0)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹にも、{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(OPPONENT);
            damage_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(OPPONENT);
            damage_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "ダメカンがのっている相手のベンチポケモン{n}匹にも、{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(OPPONENT);
            damage_chosen(group, PokemonFilter::Damaged, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "自分のベンチポケモン{n}匹にも、{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(YOU);
            damage_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    // ダメージの表記の無いワザ。弱点・抵抗力はバトルポケモンにだけ計算する（上級ガイド p.22〜23）。
    Phrase {
        key: "相手のポケモン{n}匹に、{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Field(OPPONENT);
            damage_without_printed(damage_chosen(
                group,
                PokemonFilter::Any,
                p.n(0)?,
                p.n(1)?,
                v,
            ))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のポケモン{n}匹に、それぞれ{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Field(OPPONENT);
            damage_without_printed(damage_chosen(
                group,
                PokemonFilter::Any,
                p.n(0)?,
                p.n(1)?,
                v,
            ))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "{who}にも、それぞれ{n}ダメージ。",
        build: |p, _| match p.who(0)? {
            Who::Fixed(target @ Target::Bench(_)) => damage(also_damage(target, p.n(0)?)),
            Who::Fixed(_) | Who::ChooseOne(_) => Err(BuildError::Unsupported(
                "「にも、それぞれ」はベンチポケモン全員のときだけ",
            )),
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "{who}に、それぞれ{n}ダメージ。",
        build: |p, _| match p.who(0)? {
            who @ Who::Fixed(target) if who.is_group() => {
                damage_without_printed(damage(also_damage(target, p.n(0)?)))
            }
            Who::Fixed(_) | Who::ChooseOne(_) => {
                Err(BuildError::Unsupported("「それぞれ」は全員のときだけ"))
            }
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    // 2 つ目の {n} はダメージの表記の数で、素点には表記を使う。
    Phrase {
        key: "コインを{n}回投げ、オモテの数×{n}ダメージ。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(Expr::Const(p.n(0)?)), v)?;
            Ok(Piece::Damage {
                parts: before_damage(flip).and(times_damage(Expr::Heads(coins))),
                times_unit: Some(p.n(1)?),
                without_printed: false,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::UntilTails, v)?;
            Ok(Piece::Damage {
                parts: before_damage(flip).and(times_damage(Expr::Heads(coins))),
                times_unit: Some(p.n(0)?),
                without_printed: false,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "コインを{n}回投げ、オモテの数×{n}ダメージ追加。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(Expr::Const(p.n(0)?)), v)?;
            damage(before_damage(flip).and(bonus_damage(mul(Expr::Heads(coins), p.n(1)?))))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::UntilTails, v)?;
            damage(before_damage(flip).and(bonus_damage(mul(Expr::Heads(coins), p.n(0)?))))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}×{n}ダメージ追加。",
        build: |p, _| damage(bonus_damage(mul(p.count(0)?.expr(&p.params)?, p.n(0)?))),
        follow: Follow::Nothing,
    },
    // {n} はダメージの表記の数で、素点には表記を使う。
    Phrase {
        key: "{count}×{n}ダメージ。",
        build: |p, _| {
            Ok(Piece::Damage {
                parts: times_damage(p.count(0)?.expr(&p.params)?),
                times_unit: Some(p.n(0)?),
                without_printed: false,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{n}ダメージ追加。",
        build: |p, _| Ok(Piece::Bonus(Expr::Const(p.n(0)?))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_, _| Ok(Piece::DamageRule(without_weakness())),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_, _| Ok(Piece::DamageRule(ignoring_effects())),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザのダメージは、弱点・抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_, _| {
            Ok(Piece::DamageRule(
                without_weakness().and(ignoring_effects()),
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは失敗。",
        build: |_, _| Ok(Piece::Fail),
        follow: Follow::Nothing,
    },
    // --- 特殊状態、回復、ダメカン ---
    // ベンチのポケモンは特殊状態にならない（あそびかた「特殊状態」）ので、バトル場のポケモンだけ。
    Phrase {
        key: "{who}を{condition}にする。",
        build: |p, _| match p.who(0)? {
            Who::Fixed(target @ (Target::This | Target::Active(_))) => {
                effect(Effect::apply_condition(target, p.params.condition(0)?))
            }
            Who::Fixed(_) | Who::ChooseOne(_) => Err(BuildError::Unsupported(
                "特殊状態にできるのはバトルポケモンだけ",
            )),
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンを{condition}と{condition}にする。",
        build: |p, _| {
            let target = Target::Active(OPPONENT);
            effect(Effect::seq([
                Effect::apply_condition(target, p.params.condition(0)?),
                Effect::apply_condition(target, p.params.condition(1)?),
            ]))
        },
        follow: Follow::Nothing,
    },
    // 回復する効果では、ダメカンののっていないポケモンを選ばせない（上級ガイド p.27）。
    Phrase {
        key: "{who}のHPを「{n}」回復する。",
        build: |p, v| {
            let who = p.who(0)?;
            if who.is_group() {
                return Err(BuildError::Unsupported("全員は「それぞれ」の型で読む"));
            }
            let amount = p.n(0)?;
            effect(on_who(who, PokemonFilter::Damaged, v, |target| {
                Effect::Heal {
                    target,
                    amount: Expr::Const(amount),
                }
            })?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{who}のHPを、それぞれ「{n}」回復する。",
        build: |p, _| match p.who(0)? {
            who @ Who::Fixed(target) if who.is_group() => effect(Effect::Heal {
                target,
                amount: Expr::Const(p.n(0)?),
            }),
            Who::Fixed(_) | Who::ChooseOne(_) => {
                Err(BuildError::Unsupported("「それぞれ」は全員のときだけ"))
            }
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{who}に、ダメカンを{n}個のせる。",
        build: |p, v| {
            if p.who(0)?.is_group() {
                return Err(BuildError::Unsupported(
                    "全員にのせる数は「それぞれ」が無いと決まらない",
                ));
            }
            let count = p.n(0)?;
            effect(on_who(p.who(0)?, PokemonFilter::Any, v, |target| {
                Effect::PlaceDamageCounters {
                    target,
                    count: Expr::Const(count),
                }
            })?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ダメカン{n}個を、相手のベンチポケモンに好きなようにのせる。",
        build: |p, v| {
            effect(Effect::distribute_damage_counters(
                PokemonGroup::Bench(OPPONENT),
                Expr::Const(p.n(0)?),
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ダメカン{n}個を、相手のポケモンに好きなようにのせる。",
        build: |p, v| {
            effect(Effect::distribute_damage_counters(
                PokemonGroup::Field(OPPONENT),
                Expr::Const(p.n(0)?),
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    // --- 次の番の効果（受けた効果なので、にげる・入れ替え・進化で消える） ---
    Phrase {
        key: "次の自分の番、このポケモンはワザが使えない。",
        build: |_, _| {
            effect(continuous(
                Target::This,
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OwnNextTurn,
            ))
        },
        follow: Follow::Nothing,
    },
    // 「」はこのワザ自身の名前（上級ガイド p.33）。
    Phrase {
        key: "次の自分の番、このポケモンは「{card_name}」が使えない。",
        build: |p, _| {
            effect(continuous(
                Target::This,
                ContinuousEffect::CannotUseAttack(p.params.attack(0)?),
                Duration::OwnNextTurn,
            ))
        },
        follow: Follow::Nothing,
    },
    // 相手の番には相手のワザだけを受けるので、ダメージの出どころの条件は付けない。
    Phrase {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。",
        build: |p, _| {
            effect(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -p.params.signed(0)?,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンはワザのダメージを受けない。",
        build: |_, _| {
            effect(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                Duration::OpponentsNextTurn,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンはワザのダメージや効果を受けない。",
        build: |_, _| {
            let duration = Duration::OpponentsNextTurn;
            effect(Effect::seq([
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                    duration,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackEffects(DamageCondition::Always),
                    duration,
                ),
            ]))
        },
        follow: Follow::Nothing,
    },
    // 「このワザを受けたポケモン」は、ワザのダメージを与えた相手のバトルポケモン。
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンは、にげられない。",
        build: |_, _| {
            effect(continuous(
                Target::Active(OPPONENT),
                ContinuousEffect::Cannot(PokemonAction::Retreat),
                Duration::OpponentsNextTurn,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンは、ワザが使えない。",
        build: |_, _| {
            effect(continuous(
                Target::Active(OPPONENT),
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OpponentsNextTurn,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。",
        build: |p, _| {
            effect(continuous(
                Target::Active(OPPONENT),
                ContinuousEffect::DamageDealt {
                    amount: -p.params.signed(0)?,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            ))
        },
        follow: Follow::Nothing,
    },
    // プレイヤーが受ける効果なので、ワザを使ったポケモンが場を離れても続く（上級ガイド p.37）。
    Phrase {
        key: "次の相手の番、相手は手札からグッズを出して使えない。",
        build: |_, _| {
            effect(Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                duration: Duration::OpponentsNextTurn,
            })
        },
        follow: Follow::Nothing,
    },
    // --- 山札、手札、トラッシュ ---
    Phrase {
        key: "自分の山札を{n}枚引く。",
        build: |p, _| {
            effect(Effect::Draw {
                player: YOU,
                count: Expr::Const(p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    // 「その後、山札を{n}枚引く。」など、前の文から自分の山札と分かるもの（AFTER_THEN）。
    Phrase {
        key: "山札を{n}枚引く。",
        build: |p, _| {
            effect(Effect::Draw {
                player: YOU,
                count: Expr::Const(p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札が{n}枚になるように、山札を引く。",
        build: |p, _| {
            let hand = Expr::CardsIn {
                player: YOU,
                zone: CardZone::Hand,
            };
            effect(Effect::Draw {
                player: YOU,
                count: Expr::Sub(Box::new(Expr::Const(p.n(0)?)), Box::new(hand)),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札をすべて山札にもどして切る。",
        build: |_, _| effect(Effect::ShuffleHandIntoDeck { player: YOU }),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            effect(Effect::DiscardDeckTop {
                player: YOU,
                count: Expr::Const(p.n(0)?),
                store: v.fresh()?,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            effect(Effect::DiscardDeckTop {
                player: OPPONENT,
                count: Expr::Const(p.n(0)?),
                store: v.fresh()?,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚選び、手札に加える。",
        build: |p, v| search(p, exactly(p.n(0)?), Destination::Hand, false, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、手札に加える。",
        build: |p, v| search(p, up_to(p.n(0)?), Destination::Hand, false, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| search(p, exactly(p.n(0)?), Destination::Hand, true, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| search(p, up_to(p.n(0)?), Destination::Hand, true, v),
        follow: Follow::Shuffle,
    },
    // ベンチに出すときは、空きより多くは選ばせず、空きが無ければ山札を見ない（上級ガイド p.31）。
    Phrase {
        key: "自分の山札から{cards}を{n}枚選び、ベンチに出す。",
        build: |p, v| search(p, exactly(p.n(0)?), Destination::Bench, false, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、ベンチに出す。",
        build: |p, v| search(p, up_to(p.n(0)?), Destination::Bench, false, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚選び、このポケモンにつける。",
        build: |p, v| {
            let attach = attach_to_this(CardZone::Deck, p, exactly(p.n(0)?), v)?;
            effect(shuffled(attach))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。",
        build: |p, v| {
            let attach = attach_to_this(CardZone::Deck, p, up_to(p.n(0)?), v)?;
            effect(shuffled(attach))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let to = PokemonGroup::Field(YOU);
            let attach = attach_freely_from(CardZone::Deck, p, up_to(p.n(0)?), to, v)?;
            effect(shuffled(attach))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、手札に加える。",
        build: |p, v| take_from_discard(p, exactly(p.n(0)?), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚まで選び、手札に加える。",
        build: |p, v| take_from_discard(p, up_to(p.n(0)?), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| take_from_discard(p, exactly(p.n(0)?), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| take_from_discard(p, up_to(p.n(0)?), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。",
        build: |p, v| effect(attach_to_this(CardZone::Discard, p, exactly(p.n(0)?), v)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。",
        build: |p, v| {
            let to = PokemonGroup::Bench(YOU);
            effect(attach_freely_from(
                CardZone::Discard,
                p,
                up_to(p.n(0)?),
                to,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let to = PokemonGroup::Field(YOU);
            effect(attach_freely_from(
                CardZone::Discard,
                p,
                up_to(p.n(0)?),
                to,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    // 相手が自分の手札から選ぶので、選ぶのは相手で、見えるのも相手だけ。
    Phrase {
        key: "相手は相手自身の手札を{n}枚選び、トラッシュする。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: OPPONENT,
                    from: CardSource::Zone {
                        player: OPPONENT,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: exactly(p.n(0)?),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Discard,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- エネルギー ---
    // ワザを使うプレイヤーが選ぶ。相手のポケモンについているエネルギーも同じ。
    Phrase {
        key: "{who}についているエネルギーを{n}個選び、トラッシュする。",
        build: |p, v| match p.who(0)? {
            Who::Fixed(target @ (Target::This | Target::Active(_))) => {
                effect(Effect::discard_energy(target, exactly(p.n(0)?), v.fresh()?))
            }
            Who::Fixed(_) | Who::ChooseOne(_) => {
                Err(BuildError::Unsupported("1 匹に決まるポケモンだけ"))
            }
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{who}についているエネルギーを、すべてトラッシュする。",
        build: |p, v| match p.who(0)? {
            Who::Fixed(target @ (Target::This | Target::Active(_))) => {
                let store = v.fresh()?;
                effect(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(target),
                        filter: CardFilter::Any,
                        store,
                    },
                    Effect::MoveCards {
                        cards: store,
                        to: Destination::Discard,
                    },
                ]))
            }
            Who::Fixed(_) | Who::ChooseOne(_) => {
                Err(BuildError::Unsupported("1 匹に決まるポケモンだけ"))
            }
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについているエネルギーを{n}個選び、手札にもどす。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: exactly(p.n(0)?),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Hand,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 入れ替え（上級ガイド p.25〜26） ---
    Phrase {
        key: "このポケモンをベンチポケモンと入れ替える。",
        build: |_, v| effect(Effect::switch_own_active(v.fresh()?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_, v| effect(Effect::switch_opponent_active(v.fresh()?)),
        follow: Follow::RequiredNote(OPPONENT_CHOOSES_NOTE),
    },
    Phrase {
        key: "相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。",
        build: |p, v| {
            if p.n(0)? != 1 {
                return Err(BuildError::Unsupported("入れ替えるのは 1 匹だけ"));
            }
            effect(Effect::gust_opponent(v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |_, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Hand,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
];

/// 条件の句の型（「〜なら、」）。
pub(crate) const CONDITIONS: &[Condition] = &[
    Condition {
        key: "{who}にダメカンがのっている",
        build: |p| Ok(at_least_one(Expr::DamageCounters(fixed(p)?))),
    },
    Condition {
        key: "{who}にダメカンがのっていない",
        build: |p| {
            Ok(Cond::Not(Box::new(at_least_one(Expr::DamageCounters(
                fixed(p)?,
            )))))
        },
    },
    // 「このポケモンにダメカンがのっているなら」と同じく、ベンチのどれかにのっていれば満たす。
    Condition {
        key: "自分のベンチポケモンにダメカンがのっている",
        build: |_| Ok(at_least_one(Expr::DamageCounters(Target::Bench(YOU)))),
    },
    Condition {
        key: "このポケモンに{type}エネルギーがついている",
        build: |p| {
            let energies = Expr::EnergiesOf(Target::This, p.params.energy_type(0)?);
            Ok(at_least_one(energies))
        },
    },
    Condition {
        key: "相手のサイドの残り枚数が{n}枚以下",
        build: |p| Ok(at_most(Expr::PrizesRemaining(OPPONENT), p.n(0)?)),
    },
    Condition {
        key: "自分のサイドの残り枚数が{n}枚以下",
        build: |p| Ok(at_most(Expr::PrizesRemaining(YOU), p.n(0)?)),
    },
    Condition {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多い",
        build: |_| {
            Ok(Cond::Compare(
                Expr::PrizesRemaining(YOU),
                Cmp::Gt,
                Expr::PrizesRemaining(OPPONENT),
            ))
        },
    },
    Condition {
        key: "相手の手札が{n}枚以下",
        build: |p| Ok(at_most(hand(OPPONENT), p.n(0)?)),
    },
    Condition {
        key: "自分の手札と相手の手札が同じ枚数",
        build: |_| Ok(Cond::Compare(hand(YOU), Cmp::Eq, hand(OPPONENT))),
    },
    Condition {
        key: "自分のベンチポケモンが{n}匹以下",
        build: |p| Ok(at_most(Expr::PokemonCount(Target::Bench(YOU)), p.n(0)?)),
    },
    Condition {
        key: "この番に、このポケモンがベンチからバトル場に出ていた",
        build: |_| Ok(Cond::MovedFromBench(Target::This)),
    },
];

/// 1 匹に決まるポケモン。「全員に〜なら」は「どれかに」と読めないので扱わない。
fn fixed(p: &Bound) -> Result<Target, BuildError> {
    let who = p.who(0)?;
    if who.is_group() {
        return Err(BuildError::Unsupported("全員の条件は扱わない"));
    }
    who.fixed().ok_or(BuildError::Unsupported(
        "選ぶポケモンには条件を付けられない",
    ))
}

fn hand(player: PlayerSpec) -> Expr {
    Expr::CardsIn {
        player,
        zone: CardZone::Hand,
    }
}

fn at_least_one(count: Expr) -> Cond {
    Cond::Compare(count, Cmp::Ge, Expr::Const(1))
}

fn at_most(count: Expr, n: u16) -> Cond {
    Cond::Compare(count, Cmp::Le, Expr::Const(n))
}

/// 条件を満たせば 1、満たさなければ 0 になる式（「〜なら、{n}ダメージ追加」の量に掛ける）。
/// 式は 0 以上で、引き算は 0 で止まる（[`Expr::Sub`]）ことを使う。式にできない条件は `None`。
pub(crate) fn indicator(cond: &Cond) -> Option<Expr> {
    let one = || Box::new(Expr::Const(1));
    let min1 = |e: Expr| Expr::Min(Box::new(e), one());
    // a > b
    let greater = |a: Expr, b: Expr| min1(Expr::Sub(Box::new(a), Box::new(b)));
    let plus1 = |e: Expr| Expr::Add(Box::new(e), one());
    let not = |e: Expr| Expr::Sub(one(), Box::new(e));
    match cond {
        Cond::Compare(a, cmp, b) => {
            let (a, b) = (a.clone(), b.clone());
            Some(match cmp {
                Cmp::Gt => greater(a, b),
                Cmp::Lt => greater(b, a),
                Cmp::Ge => greater(plus1(a), b),
                Cmp::Le => greater(plus1(b), a),
                Cmp::Ne => min1(Expr::Add(
                    Box::new(greater(a.clone(), b.clone())),
                    Box::new(greater(b, a)),
                )),
                Cmp::Eq => not(min1(Expr::Add(
                    Box::new(greater(a.clone(), b.clone())),
                    Box::new(greater(b, a)),
                ))),
            })
        }
        Cond::Not(inner) => Some(not(indicator(inner)?)),
        Cond::And(_)
        | Cond::Or(_)
        | Cond::KnockedOutLastTurn(_)
        | Cond::Evolved(_)
        | Cond::MovedFromBench(_)
        | Cond::Healed(_)
        | Cond::InCondition(..)
        | Cond::IsActive(_)
        | Cond::UsedAbilityNamed(..) => None,
    }
}

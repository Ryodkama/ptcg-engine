//! 句の型：効果文の 1 文（または「〜なら、」のあとの 1 句）と、効果の木の部品の対応
//! （docs/design-cards.md 10.3）。
//!
//! 型の書き方は登録の鍵と同じで、`{n}` などの値は [`Params`] から引く。
//! 組み立てだけが使う `{who}`、`{cards}`、`{count}` などは [`crate::slot`] の表の言い回しに展開する。

use std::fmt;

use ptcg_cards::ParamError;
use ptcg_cards::parts::{
    AttackText, Params, bonus_damage, damage_weakness, effects, ignoring_effects, minus_damage,
    times_damage, usable_on_first_turn, usable_when, without_weakness,
};
use ptcg_engine::{
    AttackSource, AttackerKind, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond,
    ContinuousEffect, DamageCondition, DamageSpec, Destination, Duration, Effect, EvolveTiming,
    Expr, FieldFilter, Flips, Hp, KnockOutCondition, LastAttacker, PlayerSpec, PokemonAction,
    PokemonFilter, PokemonGroup, Position, Recipients, Selection, SpecialCondition, Target,
    TrainerKind, Trigger, TriggerWhen, Var, WeaknessRule, Whose,
};

use crate::slot::{
    Coins, Count, Held, SlotValue, Who, any_energy, has_kind, name_part, special_energy,
};

pub(crate) mod ability;
pub(crate) mod black_white;
pub(crate) mod cards;
pub(crate) mod energy;
pub(crate) mod field;
pub(crate) mod fossils;
pub(crate) mod lost_zone;
pub(crate) mod older;
pub(crate) mod passive;
pub(crate) mod sun_moon;
pub(crate) mod sun_moon_energy;
pub(crate) mod sun_moon_mechanisms;
pub(crate) mod sun_moon_passive;
pub(crate) mod usage;
pub(crate) mod xy;
pub(crate) mod xy_energy;
pub(crate) mod xy_mechanisms;

/// 句の型の表。ワザ、特性、トレーナーズのどれでも使う。
pub(crate) const TABLES: &[&[Phrase]] = &[
    PHRASES,
    usage::PHRASES,
    cards::PHRASES,
    field::PHRASES,
    fossils::PHRASES,
    lost_zone::PHRASES,
    older::PHRASES,
    sun_moon::PHRASES,
    black_white::PHRASES,
    xy::PHRASES,
    xy_mechanisms::PHRASES,
    sun_moon_mechanisms::PHRASES,
];

/// 条件の句の型の表。
pub(crate) const CONDITION_TABLES: &[&[Condition]] = &[
    CONDITIONS,
    usage::CONDITIONS,
    field::CONDITIONS,
    lost_zone::CONDITIONS,
    older::CONDITIONS,
    sun_moon::CONDITIONS,
    black_white::CONDITIONS,
    xy::CONDITIONS,
    sun_moon_mechanisms::CONDITIONS,
];

/// 「」の名前のカードを指す条件の句の型の表。
pub(crate) const NAMED_CONDITION_TABLES: &[&[Condition]] = &[
    field::NAMED_CONDITIONS,
    older::NAMED_CONDITIONS,
    black_white::NAMED_CONDITIONS,
];

/// 「」の名前のカードを指す句の型の表。
pub(crate) const NAMED_TABLES: &[&[Phrase]] = &[
    usage::NAMED,
    usage::ATTACK_NAMED,
    cards::NAMED,
    field::NAMED,
    fossils::NAMED,
    older::NAMED,
    sun_moon::NAMED,
    black_white::NAMED,
    xy::NAMED,
];

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// 句から作った部品。つなぎの規則が、種類ごとにワザの定義のどこに入れるかを決める。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Piece {
    /// 段階 5 の効果。「その後」や「オモテなら」で組み合わせられる。
    Effect(Effect),
    /// 段階 5 の効果のうち、ダメージの表記の無いワザにだけ使えるもの（「新しく出てきたポケモンに
    /// {n}ダメージ」など）。理由は [`Hit::without_printed`] と同じか、句の型に書く。
    EffectWithoutPrinted(Effect),
    /// 相手のバトルポケモンへのダメージの量を決める部品（「×」「ダメージ追加」「小さくなる」）。
    Damage {
        /// 量を決めるために、ダメージの前に行うこと（コインを投げる、カードをトラッシュする）。
        first: Option<Effect>,
        /// 部品。
        parts: Box<AttackText>,
        /// `first` で 1 枚も選ばないことができ、「のぞむなら、」を付けても同じ意味になるか。
        may_choose_none: bool,
    },
    /// ポケモンにダメージを与える句（「このポケモンにも」「相手のポケモン1匹に」）。
    Hit(Hit),
    /// ダメージの計算のしかたを変える部品（「弱点・抵抗力を計算しない」）。
    DamageRule(AttackText),
    /// 「{n}ダメージ追加」の量。条件（「〜なら、」「オモテなら、」）と組み合わせてだけ使う。
    Bonus(Expr),
    /// 「このワザは失敗」。条件と組み合わせてだけ使う。
    Fail,
    /// 「このワザは使えない」。条件と組み合わせてだけ使い、使えるかをワザを選ぶ前に決める。
    Unusable,
    /// ワザを使える番や条件を決める部品（「このワザは、先攻プレイヤーの最初の番でも使える」）。
    Usable(AttackText),
    /// 「自分はコインを1回投げる」。続く「オモテなら、」が結果を使う。
    Flip,
    /// 「このどくでのせるダメカンの数は{n}個になる」。前の文の、その特殊状態にする効果を変える。
    ConditionCounters(SpecialCondition, u8),
    /// 山札を見て、その中から選んで動かす句。見た残りの扱いは、続く「残りのカードは〜」の文が決める。
    Look {
        /// 見る、選ぶ、動かす。
        effects: Vec<Effect>,
        /// 見たカード。
        looked: Var,
        /// 選んだカード。
        chosen: Var,
        /// 選んだカードをつける先がいる、ベンチに空きがある、の条件。満たさなければ、山札を見ずに終える。
        needed: Option<Cond>,
    },
    /// 「引く枚数は{n}枚になる」。条件と組み合わせてだけ使い、前の文で引く枚数を変える。
    DrawInstead(u16),
    /// 「{n}枚になるように引く」。条件と組み合わせてだけ使い、前の文の「{n}枚になるように」を変える。
    DrawUpToInstead(u16),
}

impl Piece {
    /// 引く枚数を変える句なら、変えたあとの枚数。
    pub(crate) fn drawn_instead(&self) -> Option<Expr> {
        match self {
            Piece::DrawInstead(n) => Some(Expr::Const(*n)),
            Piece::DrawUpToInstead(n) => Some(short_of(*n)),
            Piece::Effect(_)
            | Piece::EffectWithoutPrinted(_)
            | Piece::Damage { .. }
            | Piece::Hit(_)
            | Piece::DamageRule(_)
            | Piece::Bonus(_)
            | Piece::Fail
            | Piece::Unusable
            | Piece::Usable(_)
            | Piece::Flip
            | Piece::ConditionCounters(..)
            | Piece::Look { .. } => None,
        }
    }
}

/// 多くとるサイドの枚数。
fn more_prizes(p: &Bound) -> Result<i8, BuildError> {
    i8::try_from(p.n(0)?).map_err(|_| BuildError::Unsupported("サイドの枚数が多すぎる"))
}

/// 自分の手札が `n` 枚になるまでに足りない枚数。
pub(crate) fn short_of(n: u16) -> Expr {
    Expr::Sub(Box::new(Expr::Const(n)), Box::new(hand(YOU)))
}

/// ポケモンに与えるダメージ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hit {
    /// ダメージを与えるポケモンを選ぶ効果。
    pub(crate) choose: Option<Effect>,
    /// ダメージを与えるポケモン。
    pub(crate) target: Target,
    /// 1 匹に与える量。
    pub(crate) amount: Expr,
    /// 相手のバトルポケモンにもダメージを与えうる句（「相手のポケモン1匹に、{n}ダメージ」）。
    /// 表記のダメージと二重にならないよう、ダメージの表記の無いワザにだけ使える。
    pub(crate) without_printed: bool,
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
pub(crate) struct Vars {
    next: Option<u8>,
    /// 最後にエネルギーをつけるか回復するために選んだポケモン（「つけたポケモン」）。
    pokemon: Option<Var>,
    /// 最後にトラッシュした、相手のカードのあった場所（「さらに{n}枚トラッシュする」）。
    discarded_from: Option<CardZone>,
    /// 最後に回復したポケモン（「回復したポケモン」）。
    healed: Option<Var>,
    /// 最後に見た、山札のカード（「そのカード」）。
    looked: Option<Var>,
    /// 今の文で投げたコイン。
    coins: Option<Var>,
}

impl Default for Vars {
    fn default() -> Self {
        Self {
            next: Some(0),
            pokemon: None,
            discarded_from: None,
            healed: None,
            looked: None,
            coins: None,
        }
    }
}

impl Vars {
    pub(crate) fn fresh(&mut self) -> Result<Var, BuildError> {
        let var = Var(self.next.ok_or(BuildError::TooManyVars)?);
        self.next = var.0.checked_add(1);
        Ok(var)
    }

    /// 今の文で投げたコイン。次の文には残さない。
    pub(crate) fn take_coins(&mut self) -> Option<Var> {
        self.coins.take()
    }

    /// 前の文で選んだポケモン。
    pub(crate) fn chosen_pokemon(&self) -> Result<Target, BuildError> {
        self.pokemon
            .map(Target::Chosen)
            .ok_or(BuildError::Unsupported("前の文でポケモンを選んでいない"))
    }
}

/// 型に当てはまった値。
#[derive(Debug, Clone)]
pub(crate) struct Bound {
    pub(crate) params: Params,
    pub(crate) slots: Vec<SlotValue>,
}

impl Bound {
    pub(crate) fn n(&self, index: usize) -> Result<u16, BuildError> {
        Ok(self.params.n(index)?)
    }

    pub(crate) fn slot(&self, index: usize) -> Result<&SlotValue, BuildError> {
        self.slots
            .get(index)
            .ok_or(BuildError::Unsupported("型に無い変数を引いた"))
    }

    /// `index` 番目の組み立てだけが使う変数を、`{who}` として引く。
    pub(crate) fn who(&self, index: usize) -> Result<Who, BuildError> {
        let SlotValue::Who(value) = self.slot(index)? else {
            return Err(BuildError::Unsupported("{who} ではない変数を引いた"));
        };
        Ok(*value)
    }

    /// `{cards}`、`{energy}`、`{energy_kind}`。
    pub(crate) fn cards(&self, index: usize) -> Result<CardFilter, BuildError> {
        let SlotValue::Cards(value) = self.slot(index)? else {
            return Err(BuildError::Unsupported("{cards} ではない変数を引いた"));
        };
        Ok(value.clone())
    }

    pub(crate) fn count(&self, index: usize) -> Result<&Count, BuildError> {
        let SlotValue::Count(value) = self.slot(index)? else {
            return Err(BuildError::Unsupported("{count} ではない変数を引いた"));
        };
        Ok(value)
    }

    pub(crate) fn held(&self, index: usize) -> Result<Held, BuildError> {
        let SlotValue::Held(value) = self.slot(index)? else {
            return Err(BuildError::Unsupported("{held} ではない変数を引いた"));
        };
        Ok(value.clone())
    }

    pub(crate) fn kind(&self, index: usize) -> Result<&[PokemonFilter], BuildError> {
        let SlotValue::Kind(value) = self.slot(index)? else {
            return Err(BuildError::Unsupported("{kind} ではない変数を引いた"));
        };
        Ok(value)
    }

    /// 1 つのタグで表せる `{kind}`。
    pub(crate) fn tag(&self, index: usize) -> Result<CardTag, BuildError> {
        match self.kind(index)? {
            [PokemonFilter::WithTag(tag)] => Ok(*tag),
            _ => Err(BuildError::Unsupported("タグで表せる種類だけ")),
        }
    }

    fn coins(&self, index: usize) -> Result<Coins, BuildError> {
        let SlotValue::Coins(value) = self.slot(index)? else {
            return Err(BuildError::Unsupported("{coins} ではない変数を引いた"));
        };
        Ok(*value)
    }

    fn mine(&self, index: usize) -> Result<PokemonGroup, BuildError> {
        let SlotValue::Mine(value) = self.slot(index)? else {
            return Err(BuildError::Unsupported("{mine} ではない変数を引いた"));
        };
        Ok(*value)
    }

    pub(crate) fn pile(&self, index: usize) -> Result<CardZone, BuildError> {
        let SlotValue::Pile(value) = self.slot(index)? else {
            return Err(BuildError::Unsupported("{pile} ではない変数を引いた"));
        };
        Ok(*value)
    }
}

/// 句のあとに続けなければならない、または続けてよい文。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Follow {
    /// 何も続かない。
    Nothing,
    /// 「そして山札を切る。」が続く。山札を見る句で、部品は山札を切るところまで含む。
    Shuffle,
    /// 「そして山札を切る。」と、そのあとにこの注記が続く。
    ShuffleThenNote(&'static str),
    /// この注記（［］の中、または［］の無い同じ文）を続けてよい。
    Note(&'static str),
    /// この注記が続かなければならない。
    RequiredNote(&'static str),
    /// 「残りのカードは〜」が続かなければならない（[`Piece::Look`]）。
    Rest,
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

/// 「〜し、」の「〜」の型。後の句の前に行う効果を作る。
#[derive(Clone)]
pub(crate) struct Lead {
    /// 型。「し、」までを含む。
    pub(crate) key: &'static str,
    /// 型の値から効果を作る。
    pub(crate) build: fn(&Bound, &mut Vars) -> Result<Effect, BuildError>,
}

impl fmt::Debug for Lead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lead").field("key", &self.key).finish()
    }
}

/// 条件の句の型（「〜なら、」の「〜」）。
#[derive(Clone)]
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

impl Keyed for Lead {
    fn key(&self) -> &'static str {
        self.key
    }
}

impl Keyed for Condition {
    fn key(&self) -> &'static str {
        self.key
    }
}

/// 「その後、」のあとにだけ置ける句の型と、前の文の句の型。空なら、前の文は何でもよい。
/// どの山札か、どのポケモンかを前の文から読む。
pub(crate) const AFTER_THEN: &[(&str, &[&str])] = &[
    ("山札を{n}枚引く。", &[]),
    ("新しく出てきたポケモンに{n}ダメージ。", SWITCHES_OPPONENT),
    (
        "新しく出てきたポケモンを{condition}にする。",
        SWITCHES_OPPONENT,
    ),
];

/// すぐ前の文が、これらの句の型でなければならない句の型。
pub(crate) const AFTER: &[(&str, &[&str])] = &[(
    "さらに{n}枚トラッシュする。",
    &[
        "相手の山札を上から{n}枚トラッシュする。",
        "相手は相手自身の手札を{n}枚選び、トラッシュする。",
    ],
)];

/// 条件が決まっている句の型と、文の始め。句だけでは、どのポケモンか、いつのきぜつかが決まらない。
pub(crate) const NEEDS_CONDITION: &[(&str, &str)] = &[
    ("そのポケモンをきぜつさせる。", "相手のバトルポケモン"),
    ("そのポケモンを{condition}にする。", "相手のバトルポケモン"),
    (
        MORE_PRIZES,
        "このワザのダメージで、相手のポケモンがきぜつしたなら、",
    ),
];

/// このワザのダメージできぜつしたポケモンのぶんのサイドを多くとる句の型。
pub(crate) const MORE_PRIZES: &str = "サイドを{n}枚多くとる。";

/// 相手のバトルポケモンを入れ替える句の型。
const SWITCHES_OPPONENT: &[&str] = &[
    "相手のバトルポケモンをベンチポケモンと入れ替える。",
    "相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。",
    "相手のベンチの{kind}を{n}匹選び、バトルポケモンと入れ替える。",
    "相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。",
];

/// ベンチへのダメージの注記。ベンチのポケモンには、もともと弱点・抵抗力を計算しない（上級ガイド p.22）。
pub(crate) const BENCH_NOTE: &str = "ベンチは弱点・抵抗力を計算しない。";
/// 相手のバトルポケモンを入れ替えるときの注記。
const OPPONENT_CHOOSES_NOTE: &str = "バトル場に出すポケモンは相手が選ぶ。";
/// ワザを使うときのコインの、ウラが出たときの文。
const TAILS_FAILS_NOTE: &str = "ウラならそのワザは失敗。";

pub(crate) fn effect(e: Effect) -> Result<Piece, BuildError> {
    Ok(Piece::Effect(e))
}

/// 相手のバトルポケモンへのダメージの量を決める部品。
fn damage(first: Option<Effect>, parts: AttackText) -> Result<Piece, BuildError> {
    Ok(Piece::Damage {
        first,
        parts: Box::new(parts),
        may_choose_none: false,
    })
}

/// 「×{unit}ダメージ」。素点にはダメージの表記の数を使う。
fn times(first: Option<Effect>, count: Expr, unit: u16) -> Result<Piece, BuildError> {
    Ok(Piece::Damage {
        first,
        parts: Box::new(times_damage(count, unit)),
        may_choose_none: false,
    })
}

/// 選ばずに決まるポケモンに、`amount` のダメージを与える。
fn hit(target: Target, amount: Expr) -> Result<Piece, BuildError> {
    Ok(Piece::Hit(Hit {
        choose: None,
        target,
        amount,
        without_printed: false,
    }))
}

/// ダメージの表記の無いワザだけの句にする。
fn without_printed(piece: Result<Piece, BuildError>) -> Result<Piece, BuildError> {
    let mut piece = piece?;
    if let Piece::Hit(hit) = &mut piece {
        hit.without_printed = true;
    }
    Ok(piece)
}

pub(crate) fn exactly(n: u16) -> Selection {
    Selection::Exactly(Expr::Const(n))
}

pub(crate) fn up_to(n: u16) -> Selection {
    Selection::UpTo(Expr::Const(n))
}

/// ついているエネルギーの「{n}個」。1 枚で複数個ぶんのエネルギーは、個数で数える。
pub(crate) fn units(n: u16) -> Selection {
    Selection::Units(Expr::Const(n))
}

pub(crate) fn mul(count: Expr, n: u16) -> Expr {
    Expr::Mul(Box::new(count), Box::new(Expr::Const(n)))
}

pub(crate) fn continuous(target: Target, effect: ContinuousEffect, duration: Duration) -> Effect {
    Effect::ApplyContinuous {
        target,
        effect,
        duration,
    }
}

/// 対象に効果をかける。選ぶ指定なら、選んでからかける。
pub(crate) fn on_who(
    who: Who,
    filter: PokemonFilter,
    vars: &mut Vars,
    make: impl FnOnce(Target) -> Effect,
) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    let (choose, target) = who.resolve(filter, store);
    vars.healed = choose.is_some().then_some(store);
    Ok(match choose {
        Some(choose) => Effect::seq([choose, make(target)]),
        None => make(target),
    })
}

/// 自分が `group` から `count` 匹を選び、それぞれに `amount` のダメージを与える。
fn hit_chosen(
    group: PokemonGroup,
    filter: PokemonFilter,
    count: u16,
    amount: u16,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    hit_chosen_by(group, filter, count, vars, |_| Ok(Expr::Const(amount)))
}

/// [`hit_chosen`] と同じだが、選んだポケモンから量の式を作る。
fn hit_chosen_by(
    group: PokemonGroup,
    filter: PokemonFilter,
    count: u16,
    vars: &mut Vars,
    amount: impl FnOnce(Target) -> Result<Expr, BuildError>,
) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    let target = Target::Chosen(store);
    Ok(Piece::Hit(Hit {
        choose: Some(choose_pokemon(group, filter, count, store)),
        target,
        amount: amount(target)?,
        without_printed: false,
    }))
}

pub(crate) fn choose_pokemon(
    from: PokemonGroup,
    filter: PokemonFilter,
    count: u16,
    store: Var,
) -> Effect {
    Effect::ChoosePokemon {
        chooser: YOU,
        from,
        filter,
        selection: exactly(count),
        store,
    }
}

fn flip(count: Flips, vars: &mut Vars) -> Result<(Effect, Var), BuildError> {
    let store = vars.fresh()?;
    vars.coins = Some(store);
    Ok((
        Effect::FlipCoins {
            player: YOU,
            flips: count,
            store,
        },
        store,
    ))
}

/// 自分の山札から `filter` のカードを選んで動かす句。山札を切るところまで含む。
pub(crate) fn search(
    p: &Bound,
    selection: Selection,
    to: Destination,
    revealed: bool,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let filter = p.cards(0)?;
    if to == Destination::Bench && !only_pokemon(&filter) {
        return Err(BuildError::Unsupported("ベンチに出せるのはポケモンだけ"));
    }
    let store = vars.fresh()?;
    effect(if revealed {
        Effect::search_deck_revealed(filter, selection, to, store)
    } else {
        Effect::search_deck(filter, selection, to, store)
    })
}

/// ポケモンだけに当てはまる条件か。「たね」と書かれていなければ、進化ポケモンも山札からベンチに出せる
/// （公式 Q&A のロトム「ロトコール」とロトムVSTAR、オトシドリ「おとどけチャレンジ」）。
fn only_pokemon(filter: &CardFilter) -> bool {
    match filter {
        CardFilter::Pokemon
        | CardFilter::BasicPokemon
        | CardFilter::PokemonOfStage(_)
        | CardFilter::HpAtMost(_)
        | CardFilter::RetreatCostIs(_)
        | CardFilter::PokemonOfType(_)
        | CardFilter::PokemonWithTag(_)
        | CardFilter::PokemonWithAbility
        | CardFilter::EvolvesFrom(..)
        | CardFilter::WithSkill(_)
        | CardFilter::SameNameAsField(_)
        | CardFilter::SharesTypeWithField(_)
        | CardFilter::EvolvesFromCard(_)
        | CardFilter::EvolvesFromNameContains(_)
        | CardFilter::DifferentNameFromPicked
        | CardFilter::SameNameAsDiscarded(_)
        | CardFilter::CanBeBenched
        | CardFilter::ResistsType(_)
        | CardFilter::PokemonOfBasicEnergyOn(_)
        | CardFilter::SkipsStage1
        | CardFilter::SkipsStage1AnyTime
        | CardFilter::PokemonOfTypeAmong(_) => true,
        CardFilter::DifferentTypeFrom(_)
        | CardFilter::OtherStadium(_)
        | CardFilter::UsableSupporter => false,
        CardFilter::AllOf(filters) => filters.iter().any(only_pokemon),
        CardFilter::AnyOf(filters) => filters.iter().all(only_pokemon),
        CardFilter::Any
        | CardFilter::SameName(_)
        | CardFilter::WithTag(_)
        | CardFilter::NameContains(_)
        | CardFilter::BasicEnergy
        | CardFilter::BasicEnergyOf(_)
        | CardFilter::EnergyOf(_)
        | CardFilter::AttachableFromHand
        | CardFilter::Trainer(_)
        | CardFilter::AnyTrainer
        | CardFilter::DifferentTypeFromPicked
        | CardFilter::NotChosen(_)
        | CardFilter::Not(_) => false,
    }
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

/// エネルギーの種類だけを選べる、`index` 番目の `{cards}`。
pub(crate) fn energy_filter(p: &Bound, index: usize) -> Result<CardFilter, BuildError> {
    let filter = p.cards(index)?;
    if filter == any_energy() {
        return Ok(filter);
    }
    match filter {
        CardFilter::BasicEnergy | CardFilter::BasicEnergyOf(_) | CardFilter::EnergyOf(_) => {
            Ok(filter)
        }
        CardFilter::AllOf(_) if filter == special_energy() => Ok(filter),
        // 「水または闘エネルギー」
        CardFilter::AnyOf(ref kinds)
            if kinds
                .iter()
                .all(|kind| matches!(kind, CardFilter::EnergyOf(_))) =>
        {
            Ok(filter)
        }
        // 「それぞれちがうタイプの基本エネルギー」
        CardFilter::AllOf(ref filters) if filters.contains(&CardFilter::BasicEnergy) => Ok(filter),
        CardFilter::Any
        | CardFilter::Pokemon
        | CardFilter::BasicPokemon
        | CardFilter::PokemonOfStage(_)
        | CardFilter::HpAtMost(_)
        | CardFilter::RetreatCostIs(_)
        | CardFilter::PokemonOfType(_)
        | CardFilter::PokemonWithTag(_)
        | CardFilter::PokemonWithAbility
        | CardFilter::WithSkill(_)
        | CardFilter::SameNameAsField(_)
        | CardFilter::SharesTypeWithField(_)
        | CardFilter::EvolvesFromCard(_)
        | CardFilter::EvolvesFromNameContains(_)
        | CardFilter::DifferentNameFromPicked
        | CardFilter::OtherStadium(_)
        | CardFilter::UsableSupporter
        | CardFilter::SameNameAsDiscarded(_)
        | CardFilter::NotChosen(_)
        | CardFilter::EvolvesFrom(..)
        | CardFilter::SameName(_)
        | CardFilter::WithTag(_)
        | CardFilter::NameContains(_)
        | CardFilter::Trainer(_)
        | CardFilter::AnyTrainer
        | CardFilter::DifferentTypeFromPicked
        | CardFilter::AttachableFromHand
        | CardFilter::CanBeBenched
        | CardFilter::AllOf(_)
        | CardFilter::AnyOf(_)
        | CardFilter::Not(_)
        | CardFilter::ResistsType(_)
        | CardFilter::PokemonOfBasicEnergyOn(_)
        | CardFilter::SkipsStage1
        | CardFilter::SkipsStage1AnyTime
        | CardFilter::PokemonOfTypeAmong(_)
        | CardFilter::DifferentTypeFrom(_) => {
            Err(BuildError::Unsupported("つけられるのはエネルギーだけ"))
        }
    }
}

/// `zone` から選んでつけるエネルギー。手札からつけるなら、手札から出せるものだけを選べる。基本エネルギーを
/// 出せなくする効果は無い。
pub(crate) fn attachable(zone: CardZone, filter: CardFilter) -> CardFilter {
    if zone == CardZone::Hand && [any_energy(), special_energy()].contains(&filter) {
        filter.and(CardFilter::AttachableFromHand)
    } else {
        filter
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
            filter: attachable(zone, energy_filter(p, 0)?),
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
    attach_freely_among(zone, p, selection, to, PokemonFilter::Any, vars)
}

/// [`attach_freely_from`] と同じだが、つける先を `among` のポケモンに限る。
fn attach_freely_among(
    zone: CardZone,
    p: &Bound,
    selection: Selection,
    to: PokemonGroup,
    among: PokemonFilter,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (chosen, one, pokemon) = (vars.fresh()?, vars.fresh()?, vars.fresh()?);
    Ok(Effect::when(
        Cond::has_pokemon(to, among),
        Effect::seq([
            Effect::ChooseCards {
                chooser: YOU,
                from: CardSource::Zone { player: YOU, zone },
                filter: attachable(zone, energy_filter(p, 0)?),
                selection,
                store: chosen,
            },
            Effect::attach_freely_among(chosen, to, among, one, pokemon),
        ]),
    ))
}

/// 「1匹」「1個」しか書かれない数。2 以上なら、分け方が決まらないので扱わない。
pub(crate) fn only_one(n: u16) -> Result<(), BuildError> {
    if n == 1 {
        Ok(())
    } else {
        Err(BuildError::Unsupported("2 以上のときの分け方が決まらない"))
    }
}

/// `store` に入れたエネルギーを、`to` から選んだ 1 匹につける。1 枚も無ければ、つける先を選ばない。
fn attach_to_one(store: Var, to: PokemonGroup, vars: &mut Vars) -> Result<Effect, BuildError> {
    attach_to_one_of(store, to, PokemonFilter::Any, vars)
}

/// [`attach_to_one`] と同じだが、つける先を `filter` のポケモンに限る。
pub(crate) fn attach_to_one_of(
    store: Var,
    to: PokemonGroup,
    filter: PokemonFilter,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let pokemon = vars.fresh()?;
    vars.pokemon = Some(pokemon);
    Ok(Effect::when(
        at_least_one(Expr::Count(store)),
        Effect::seq([
            choose_pokemon(to, filter, 1, pokemon),
            Effect::AttachEnergy {
                cards: store,
                to: Target::Chosen(pokemon),
            },
        ]),
    ))
}

/// `energy` のエネルギーを `pokemon` につけ、ついたら `then` を行う。手札から出せない間や、つけられずトラッシュするとき、
/// `then` は行わない。
pub(crate) fn attach_then(
    energy: Var,
    pokemon: Var,
    then: Effect,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let to = Target::Chosen(pokemon);
    let before = vars.fresh()?;
    let attached = || Expr::CardsMatching {
        from: CardSource::Attached(to),
        filter: CardFilter::Any,
    };
    Ok(Effect::seq([
        Effect::SetNumber {
            value: attached(),
            store: before,
        },
        Effect::AttachEnergy { cards: energy, to },
        Effect::when(
            Cond::Compare(attached(), Cmp::Gt, Expr::Count(before)),
            then,
        ),
    ]))
}

/// `from` から `filter` のエネルギーを選び、`to` の 1 匹につけるか、つけ替える。つける先が
/// いなければ選ばない。
fn attach_chosen(
    from: CardSource,
    filter: CardFilter,
    selection: Selection,
    to: PokemonGroup,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    attach_chosen_among(from, filter, selection, to, PokemonFilter::Any, vars)
}

/// [`attach_chosen`] と同じだが、つける先を `among` のポケモンに限る。
pub(crate) fn attach_chosen_among(
    from: CardSource,
    filter: CardFilter,
    selection: Selection,
    to: PokemonGroup,
    among: PokemonFilter,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    let filter = match from {
        CardSource::Zone { zone, .. } => attachable(zone, filter),
        CardSource::WholeDiscard(_) => attachable(CardZone::Discard, filter),
        CardSource::Attached(_)
        | CardSource::Tools(_)
        | CardSource::Looked(_)
        | CardSource::Chosen(_)
        | CardSource::ThisCard
        | CardSource::Playing
        | CardSource::Stadium
        | CardSource::StadiumOf(_) => filter,
    };
    let choose = Effect::ChooseCards {
        chooser: YOU,
        from,
        filter,
        selection,
        store,
    };
    Ok(Effect::when(
        Cond::has_pokemon(to, among),
        Effect::seq([choose, attach_to_one_of(store, to, among, vars)?]),
    ))
}

/// `from` から選んだカードを `to` へ動かす。
pub(crate) fn move_chosen(
    from: CardSource,
    filter: CardFilter,
    selection: Selection,
    to: Destination,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from,
            filter,
            selection,
            store,
        },
        Effect::MoveCards { cards: store, to },
    ]))
}

/// `from` の `filter` のカードをすべてトラッシュし、`store` に入れる。
pub(crate) fn discard_all(from: CardSource, filter: CardFilter, store: Var) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from,
            filter,
            store,
        },
        Effect::MoveCards {
            cards: store,
            to: Destination::Discard,
        },
    ])
}

pub(crate) fn own_deck() -> CardSource {
    CardSource::Zone {
        player: YOU,
        zone: CardZone::Deck,
    }
}

pub(crate) fn hand_of(player: PlayerSpec) -> CardSource {
    CardSource::Zone {
        player,
        zone: CardZone::Hand,
    }
}

/// `choose` で `store` に入れたカードかポケモンのうち、`to`（ポケモンにつけ替えるなら `None`）に動かせるものだけを残す。このポケモンのほかのポケモンは、
/// ワザの効果を受けないことがあり、動かなかったものは数えない（公式 Q&A のスイクンと、MサーナイトEX
/// 「ディスペアーレイ」、バクーダEX「ばくふんしゃ」）。
pub(crate) fn first_movable(choose: Effect, store: Var, to: Option<Destination>) -> Effect {
    Effect::seq([choose, Effect::KeepMovable { cards: store, to }])
}

/// `{held}` をトラッシュし、その枚数でダメージが決まる句の部品。
struct Discarded {
    /// トラッシュするカードを入れる変数。
    store: Var,
    /// ダメージの前に行うこと。
    first: Effect,
    /// ダメージを決める数。
    count: Expr,
    /// ダメージのあとに行うこと。
    then: Option<Effect>,
}

impl Discarded {
    /// `first` で `store` に入れたカードをトラッシュする。
    ///
    /// ポケモンについているエネルギーは、ダメージを与えたあとにトラッシュする。ダメージは、トラッシュする前の
    /// 状態で計算するので（公式 Q&A のゲッコウガex「ぶんしんれんだ」と「ダブルターボエネルギー」）。どうぐを
    /// トラッシュする文は、みな「ダメージを与える前に」と書かれている。
    fn new(from: CardSource, first: Effect, store: Var) -> Self {
        let discard = Effect::MoveCards {
            cards: store,
            to: Destination::Discard,
        };
        let (first, then) = if let CardSource::Attached(holder) = from {
            let first = if holder == Target::This {
                first
            } else {
                first_movable(first, store, Some(Destination::Discard))
            };
            (first, Some(discard))
        } else {
            (Effect::seq([first, discard]), None)
        };
        Self {
            store,
            first,
            count: Expr::Count(store),
            then,
        }
    }

    /// `parts` で枚数からダメージを決める句。
    fn piece(self, parts: impl FnOnce(Expr) -> AttackText, may_choose_none: bool) -> Piece {
        let parts = parts(self.count);
        Piece::Damage {
            first: Some(self.first),
            parts: Box::new(match self.then {
                Some(then) => parts.and(effects(then)),
                None => parts,
            }),
            may_choose_none,
        }
    }
}

/// `{held}` から選んでトラッシュする。
fn discard_held(p: &Bound, selection: Selection, vars: &mut Vars) -> Result<Discarded, BuildError> {
    let Held { from, filter } = p.held(0)?;
    let store = vars.fresh()?;
    let choose = Effect::ChooseCards {
        chooser: YOU,
        from,
        filter,
        selection,
        store,
    };
    Ok(Discarded::new(from, choose, store))
}

/// `{coins}` を投げてから、オモテの数の式で決まる効果を行う。
fn by_heads(
    p: &Bound,
    vars: &mut Vars,
    make: impl FnOnce(Expr, &mut Vars) -> Result<Effect, BuildError>,
) -> Result<Piece, BuildError> {
    let (flip, coins) = flip(p.coins(0)?.flips(&p.params)?, vars)?;
    effect(Effect::seq([flip, make(Expr::Heads(coins), vars)?]))
}

/// 相手の手札から、オモテを見ないで `count` 枚を選んでトラッシュする。
fn discard_unseen(count: Expr, vars: &mut Vars) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    Ok(Effect::seq([
        Effect::PickUnseen {
            player: OPPONENT,
            count,
            store,
        },
        Effect::MoveCards {
            cards: store,
            to: Destination::Discard,
        },
    ]))
}

/// 相手の手札から、オモテを見ないで `count` 枚を選び、オモテを見て、相手の山札にもどして切る。
/// 選んだプレイヤーも手札の持ち主もオモテを見るので、全員に見せる。もどすカードが無ければ切らない
/// （上級ガイド p.71、「ねこばば」の FAQ）。
fn return_unseen(count: Expr, vars: &mut Vars) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    Ok(Effect::seq([
        Effect::PickUnseen {
            player: OPPONENT,
            count,
            store,
        },
        Effect::Reveal { cards: store },
        Effect::MoveCards {
            cards: store,
            to: Destination::DeckTop,
        },
        shuffle_if_any(OPPONENT, store),
    ]))
}

/// 相手の手札をすべて見て、`store` に入れる。手札の持ち主はもともと知っているので、全員に見せる。
pub(crate) fn look_at_hand(store: Var) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from: hand_of(OPPONENT),
            filter: CardFilter::Any,
            store,
        },
        Effect::Reveal { cards: store },
    ])
}

/// このポケモンと、ついているすべてのカードを、山札にもどして切る。
fn return_this_to_deck(vars: &mut Vars) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    effect(Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store,
        },
        Effect::MoveCards {
            cards: store,
            to: Destination::DeckTop,
        },
        Effect::ShuffleDeck { player: YOU },
    ]))
}

/// 期間つきの継続効果をポケモンにかける句。
pub(crate) fn lasting(
    target: Target,
    e: ContinuousEffect,
    duration: Duration,
) -> Result<Piece, BuildError> {
    effect(continuous(target, e, duration))
}

/// 「選び、山札にもどして切る」。選んだ `returned` が空なら、`player` の山札を切らない（上級ガイド p.71）。
/// 見た山札の「残りのカードは山札にもどして切る。」は別で、もどすカードが無くても切る（公式 Q&A の
/// マサキの転送、docs/design-effects.md 2.3）。
pub(crate) fn shuffle_if_any(player: PlayerSpec, returned: Var) -> Effect {
    Effect::when(
        at_least_one(Expr::Count(returned)),
        Effect::ShuffleDeck { player },
    )
}

/// `cards` を `player` の山札にもどして切る。1 枚ももどせなければ切らない（上級ガイド p.61、71）。
pub(crate) fn return_and_shuffle(player: PlayerSpec, cards: Var) -> Effect {
    Effect::MoveCards {
        cards,
        to: Destination::DeckTop,
    }
    .and_then(Effect::ShuffleDeck { player })
}

/// 山札を見てから選ぶ句の部品。山札から選ぶので、そのあとに山札を切る。
pub(crate) fn shuffled(e: Effect) -> Effect {
    Effect::seq([e, Effect::ShuffleDeck { player: YOU }])
}

/// 山札からつける `attach` のあとに山札を切る。つける先がいなければ、山札を見ずに終わるので、切りもしない
/// （公式 Q&A のパチリス「すりすりはつでん」とミュウ）。
pub(crate) fn shuffled_if_attached(attach: Effect) -> Effect {
    if let Effect::If {
        cond,
        then,
        otherwise: None,
    } = attach
    {
        Effect::when(cond, shuffled(*then))
    } else {
        shuffled(attach)
    }
}

/// `{pile}` から選んだエネルギーを、`{mine}` の 1 匹につける。
fn attach_from_pile(
    p: &Bound,
    selection: Selection,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let from = CardSource::Zone {
        player: YOU,
        zone: p.pile(0)?,
    };
    attach_chosen(from, energy_filter(p, 1)?, selection, p.mine(2)?, vars)
}

/// このポケモンについている `{energy}` を、ベンチポケモン 1 匹につけ替える。
fn move_to_bench(p: &Bound, selection: Selection, vars: &mut Vars) -> Result<Effect, BuildError> {
    let from = CardSource::Attached(Target::This);
    attach_chosen(from, p.cards(0)?, selection, PokemonGroup::Bench(YOU), vars)
}

/// `from` の `filter` のポケモンが持つワザを 1 つ選び、このワザとして使う。
fn copy_attack(
    p: &Bound,
    from: PokemonGroup,
    filter: PokemonFilter,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    only_one(p.n(0)?)?;
    let attack = vars.fresh()?;
    effect(Effect::seq([
        Effect::ChooseAttack {
            chooser: YOU,
            from: AttackSource::Pokemon(from, filter),
            optional: false,
            store: attack,
        },
        Effect::UseAttack(attack),
    ]))
}

/// 相手の山札を上から `count` 枚トラッシュする。
fn mill_opponent(count: Expr, vars: &mut Vars) -> Result<Effect, BuildError> {
    Ok(Effect::DiscardDeckTop {
        player: OPPONENT,
        count,
        store: vars.fresh()?,
    })
}

/// `group` の `{kind}` のポケモンを集める命令と、その全員。
fn collect_kind(
    p: &Bound,
    group: PokemonGroup,
    vars: &mut Vars,
) -> Result<(Effect, Target), BuildError> {
    let store = vars.fresh()?;
    let collect = Effect::CollectPokemonMatching {
        from: group,
        filter: usage::single_kind(p, 0)?,
        store,
    };
    Ok((collect, Target::Chosen(store)))
}

/// 次の相手の番、`kind` のポケモンからワザのダメージを受けない。
fn no_damage_from(kind: AttackerKind) -> Result<Piece, BuildError> {
    let effect = ContinuousEffect::NoAttackDamageFrom(kind);
    lasting(Target::This, effect, Duration::OpponentsNextTurn)
}

/// 相手が自分の手札から `count` 枚を選んでトラッシュする。
fn opponent_discards(count: u16, vars: &mut Vars) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: OPPONENT,
            from: hand_of(OPPONENT),
            filter: CardFilter::Any,
            selection: exactly(count),
            store,
        },
        Effect::MoveCards {
            cards: store,
            to: Destination::Discard,
        },
    ]))
}

/// 相手のベンチポケモンを `count` 匹選び、ついているカードごと山札にもどして切る。
fn return_bench_to_deck(count: u16, vars: &mut Vars) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    let bench = PokemonGroup::Bench(OPPONENT);
    effect(Effect::seq([
        choose_pokemon(bench, PokemonFilter::Any, count, store),
        Effect::MoveCards {
            cards: store,
            to: Destination::DeckTop,
        },
        shuffle_if_any(OPPONENT, store),
    ]))
}

/// 自分が `from` から `count` 匹を選んで `store` に入れ、きぜつさせる。
pub(crate) fn knock_out_chosen(
    from: PokemonGroup,
    filter: PokemonFilter,
    count: u16,
    store: Var,
) -> Effect {
    Effect::seq([
        choose_pokemon(from, filter, count, store),
        Effect::KnockOut {
            target: Target::Chosen(store),
        },
    ])
}

/// 変数 `pokemon` のポケモンから進化するカードを、自分の `from` から 1 枚選び、のせて進化させる。
fn evolve_chosen(from: CardZone, pokemon: Var, vars: &mut Vars) -> Result<Effect, BuildError> {
    let card = vars.fresh()?;
    Ok(Effect::seq([
        choose_evolution(from, Target::Chosen(pokemon), card),
        Effect::Evolve { card, pokemon },
    ]))
}

/// `base` のどれかから進化するカードを、自分の `from` から 1 枚選ぶ。
fn choose_evolution(from: CardZone, base: Target, store: Var) -> Effect {
    Effect::ChooseCards {
        chooser: YOU,
        from: CardSource::Zone {
            player: YOU,
            zone: from,
        },
        filter: CardFilter::EvolvesFrom(base, EvolveTiming::AnyTime),
        selection: exactly(1),
        store,
    }
}

/// このポケモンから進化するカードを、自分の `from` から選び、このポケモンにのせて進化させる。
///
/// カードの条件は `Target::This` で書き、カードを先に選ぶ。先に変数に入れると、選べるカードが無いことを
/// 使う前に確かめられない。
pub(crate) fn evolve_this(from: CardZone, vars: &mut Vars) -> Result<Effect, BuildError> {
    let (card, this) = (vars.fresh()?, vars.fresh()?);
    Ok(Effect::seq([
        choose_evolution(from, Target::This, card),
        Effect::CollectPokemon {
            target: Target::This,
            store: this,
        },
        Effect::Evolve {
            card,
            pokemon: this,
        },
    ]))
}

/// 自分の場のポケモンから進化するカードのうち `among` を山札から選び、進化元を選んで進化させる。
/// カードを先に選ぶ。順番は公式の記述に無く、C++ 版に合わせる。
pub(crate) fn evolve_own_field(
    among: impl FnOnce(CardFilter) -> CardFilter,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (card, pokemon) = (vars.fresh()?, vars.fresh()?);
    let evolutions = CardFilter::EvolvesFrom(Target::Field(YOU), EvolveTiming::AnyTime);
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: own_deck(),
            filter: among(evolutions),
            selection: exactly(1),
            store: card,
        },
        choose_pokemon(
            PokemonGroup::Field(YOU),
            PokemonFilter::EvolvesInto(card, EvolveTiming::AnyTime),
            1,
            pokemon,
        ),
        Effect::Evolve { card, pokemon },
    ]))
}

/// 変数 `pokemon` のポケモンを、選んだ順に 1 匹ずつ、山札から選んだカードで進化させる。
fn evolve_each(pokemon: Var, vars: &mut Vars) -> Result<Effect, BuildError> {
    let each = vars.fresh()?;
    Ok(Effect::ForEachPokemon {
        pokemon,
        each,
        body: Box::new(evolve_chosen(CardZone::Deck, each, vars)?),
    })
}

/// 前の相手の番に、ワザのダメージで、自分の `pokemon` のポケモンがきぜつしていた。
pub(crate) fn knocked_out_by_attack(pokemon: PokemonFilter) -> Cond {
    Cond::KnockedOutLastTurnWhere {
        player: YOU,
        pokemon,
        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
    }
}

/// `kind` のどれかが `cond` を満たす。
pub(crate) fn any_kind(kind: &[PokemonFilter], cond: impl Fn(PokemonFilter) -> Cond) -> Cond {
    let mut conds: Vec<Cond> = kind.iter().copied().map(cond).collect();
    match (conds.len(), conds.pop()) {
        (1, Some(cond)) => cond,
        (_, last) => {
            conds.extend(last);
            Cond::Or(conds)
        }
    }
}

/// この番に、自分が手札から `filter` のトレーナーズを出して使っていた。
fn played(p: &Bound) -> Result<Cond, BuildError> {
    let filter = p.cards(0)?;
    if !only_trainers(&filter) {
        return Err(BuildError::Unsupported("出して使うのはトレーナーズだけ"));
    }
    Ok(Cond::PlayedThisTurn(YOU, filter))
}

fn only_trainers(filter: &CardFilter) -> bool {
    match filter {
        CardFilter::Trainer(_) | CardFilter::AnyTrainer => true,
        CardFilter::AllOf(filters) => filters.iter().any(only_trainers),
        CardFilter::AnyOf(filters) => filters.iter().all(only_trainers),
        CardFilter::Any
        | CardFilter::Pokemon
        | CardFilter::BasicPokemon
        | CardFilter::PokemonOfStage(_)
        | CardFilter::HpAtMost(_)
        | CardFilter::RetreatCostIs(_)
        | CardFilter::PokemonOfType(_)
        | CardFilter::PokemonWithTag(_)
        | CardFilter::PokemonWithAbility
        | CardFilter::EvolvesFrom(..)
        | CardFilter::SameName(_)
        | CardFilter::WithTag(_)
        | CardFilter::NameContains(_)
        | CardFilter::BasicEnergy
        | CardFilter::BasicEnergyOf(_)
        | CardFilter::EnergyOf(_)
        | CardFilter::AttachableFromHand
        | CardFilter::CanBeBenched
        | CardFilter::DifferentTypeFromPicked
        | CardFilter::WithSkill(_)
        | CardFilter::SameNameAsField(_)
        | CardFilter::SharesTypeWithField(_)
        | CardFilter::EvolvesFromCard(_)
        | CardFilter::EvolvesFromNameContains(_)
        | CardFilter::DifferentNameFromPicked
        | CardFilter::OtherStadium(_)
        | CardFilter::UsableSupporter
        | CardFilter::SameNameAsDiscarded(_)
        | CardFilter::NotChosen(_)
        | CardFilter::Not(_)
        | CardFilter::ResistsType(_)
        | CardFilter::PokemonOfBasicEnergyOn(_)
        | CardFilter::SkipsStage1
        | CardFilter::SkipsStage1AnyTime
        | CardFilter::PokemonOfTypeAmong(_)
        | CardFilter::DifferentTypeFrom(_) => false,
    }
}

fn played_named(p: &Bound) -> Result<Cond, BuildError> {
    let named = CardFilter::SameName(p.params.card(0)?);
    Ok(Cond::PlayedThisTurn(YOU, named))
}

/// 前の自分の番に、`user` が「」の名前のワザを使っていた。
fn used_last_turn(p: &Bound, user: LastAttacker) -> Result<Cond, BuildError> {
    Ok(Cond::AttackedLastTurn {
        player: YOU,
        user,
        attack: Some(p.params.card_name(0)?.to_owned()),
    })
}

fn evolved_from(p: &Bound) -> Result<Cond, BuildError> {
    Ok(Cond::EvolvedFrom(Target::This, p.params.card(0)?))
}

fn usable(cond: Cond) -> Result<Piece, BuildError> {
    Ok(Piece::Usable(usable_when(cond)))
}

/// 「〜し、」の「〜」の型。後の句は、行えなくても続けて行う（上級ガイド p.17、37）。
pub(crate) const LEADS: &[Lead] = &[
    Lead {
        key: "このポケモンについている{energy}を{n}個トラッシュし、",
        build: |p, v| {
            let this = CardSource::Attached(Target::This);
            let selection = units(p.n(0)?);
            move_chosen(this, p.cards(0)?, selection, Destination::Discard, v)
        },
    },
    Lead {
        key: "このポケモンについている{energy}をすべてトラッシュし、",
        build: |p, v| {
            let this = CardSource::Attached(Target::This);
            Ok(discard_all(this, p.cards(0)?, v.fresh()?))
        },
    },
    Lead {
        key: "このポケモンについている{energy}を{n}個手札にもどし、",
        build: |p, v| {
            let this = CardSource::Attached(Target::This);
            let selection = units(p.n(0)?);
            move_chosen(this, p.cards(0)?, selection, Destination::Hand, v)
        },
    },
    Lead {
        key: "このポケモンについているエネルギーをすべて手札にもどし、",
        build: |_, v| {
            let store = v.fresh()?;
            Ok(Effect::seq(collect_energies(store, Destination::Hand)))
        },
    },
    Lead {
        key: "このポケモンについているエネルギーを{n}個、ロストゾーンに置き、",
        build: lost_zone::lose_own_energy,
    },
    // もどすエネルギーが無ければ切らない（上級ガイド p.71）。
    Lead {
        key: "このポケモンについているエネルギーをすべて山札にもどして切り、",
        build: |_, v| {
            let store = v.fresh()?;
            let back = collect_energies(store, Destination::DeckTop);
            Ok(Effect::seq(
                back.into_iter().chain([shuffle_if_any(YOU, store)]),
            ))
        },
    },
];

/// このポケモンについているエネルギーをすべて `store` に入れて、`to` へ動かす。
fn collect_energies(store: Var, to: Destination) -> [Effect; 2] {
    [
        Effect::CollectCards {
            from: CardSource::Attached(Target::This),
            filter: CardFilter::Any,
            store,
        },
        Effect::MoveCards { cards: store, to },
    ]
}

/// ワザの句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    // --- ダメージ（docs/design-effects.md 2.2。効果ではなくダメージ計算の一部） ---
    Phrase {
        key: "このポケモンにも{n}ダメージ。",
        build: |p, _| hit(Target::This, Expr::Const(p.n(0)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹にも、{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(OPPONENT);
            hit_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(OPPONENT);
            hit_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "ダメカンがのっている相手のベンチポケモン{n}匹にも、{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(OPPONENT);
            hit_chosen(group, PokemonFilter::Damaged, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "自分のベンチポケモン{n}匹にも、{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(YOU);
            hit_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    // ダメージの表記の無いワザ。弱点・抵抗力はバトルポケモンにだけ計算する（上級ガイド p.22〜23）。
    Phrase {
        key: "相手のポケモン{n}匹に、{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Field(OPPONENT);
            without_printed(hit_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のポケモン{n}匹に、それぞれ{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Field(OPPONENT);
            without_printed(hit_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "{who}にも、それぞれ{n}ダメージ。",
        build: |p, _| match p.who(0)? {
            Who::Fixed(target @ (Target::Bench(_) | Target::Field(YOU))) => {
                hit(target, Expr::Const(p.n(0)?))
            }
            Who::Fixed(_) | Who::ChooseOne(_) => Err(BuildError::Unsupported(
                "「にも、それぞれ」はベンチポケモンか自分のポケモンの全員のときだけ",
            )),
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "{who}に、それぞれ{n}ダメージ。",
        build: |p, _| match p.who(0)? {
            who @ Who::Fixed(target) if who.is_group() => {
                without_printed(hit(target, Expr::Const(p.n(0)?)))
            }
            Who::Fixed(_) | Who::ChooseOne(_) => {
                Err(BuildError::Unsupported("「それぞれ」は全員のときだけ"))
            }
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    // 選んだあとに数えるので、量は与えるときに決まる。
    Phrase {
        key: "相手のポケモン{n}匹に、{count}×{n}ダメージ。",
        build: |p, v| {
            let amount = mul(p.count(0)?.expr(&p.params)?, p.n(1)?);
            let group = PokemonGroup::Field(OPPONENT);
            without_printed(hit_chosen_by(group, PokemonFilter::Any, p.n(0)?, v, |_| {
                Ok(amount)
            }))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹に、{count}×{n}ダメージ。",
        build: |p, v| {
            let amount = mul(p.count(0)?.expr(&p.params)?, p.n(1)?);
            let group = PokemonGroup::Bench(OPPONENT);
            without_printed(hit_chosen_by(group, PokemonFilter::Any, p.n(0)?, v, |_| {
                Ok(amount)
            }))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のポケモン{n}匹に、そのポケモンにのっているダメカンの数×{n}ダメージ。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let unit = p.n(1)?;
            let group = PokemonGroup::Field(OPPONENT);
            without_printed(hit_chosen_by(group, PokemonFilter::Any, 1, v, |target| {
                Ok(mul(Expr::DamageCounters(target), unit))
            }))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹に、そのポケモンにのっているダメカンの数×{n}ダメージ。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let unit = p.n(1)?;
            let group = PokemonGroup::Bench(OPPONENT);
            without_printed(hit_chosen_by(group, PokemonFilter::Any, 1, v, |target| {
                Ok(mul(Expr::DamageCounters(target), unit))
            }))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹に、それぞれ{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(OPPONENT);
            hit_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::RequiredNote(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹に、{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(OPPONENT);
            without_printed(hit_chosen(group, PokemonFilter::Any, p.n(0)?, p.n(1)?, v))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "ダメカンがのっている相手のポケモン{n}匹に、それぞれ{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Field(OPPONENT);
            without_printed(hit_chosen(
                group,
                PokemonFilter::Damaged,
                p.n(0)?,
                p.n(1)?,
                v,
            ))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチポケモン全員にも、それぞれ、{count}×{n}ダメージ。",
        build: |p, _| {
            let amount = mul(p.count(0)?.expr(&p.params)?, p.n(0)?);
            hit(Target::Bench(OPPONENT), amount)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチの{kind}{n}匹に、{n}ダメージ。",
        build: |p, v| {
            let filter = PokemonFilter::WithTag(p.tag(0)?);
            let group = PokemonGroup::Bench(OPPONENT);
            without_printed(hit_chosen(group, filter, p.n(0)?, p.n(1)?, v))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手の{kind}全員に、それぞれ{n}ダメージ。",
        build: |p, v| {
            let store = v.fresh()?;
            without_printed(Ok(Piece::Hit(Hit {
                choose: Some(Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(OPPONENT),
                    filter: PokemonFilter::WithTag(p.tag(0)?),
                    store,
                }),
                target: Target::Chosen(store),
                amount: Expr::Const(p.n(0)?),
                without_printed: true,
            })))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    // 効果のあとのダメージ。通常のダメージ計算を通す（docs/design-effects.md 2.2、2.4）。
    Phrase {
        key: "新しく出てきたポケモンに{n}ダメージ。",
        build: |p, _| {
            let spec = DamageSpec::new(Target::Active(OPPONENT), Expr::Const(p.n(0)?));
            Ok(Piece::EffectWithoutPrinted(Effect::Damage(spec)))
        },
        follow: Follow::Nothing,
    },
    // 2 つ目の {n} はダメージの表記の数で、素点には表記を使う。
    Phrase {
        key: "コインを{n}回投げ、オモテの数×{n}ダメージ。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(Expr::Const(p.n(0)?)), v)?;
            times(Some(flip), Expr::Heads(coins), p.n(1)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::UntilTails, v)?;
            times(Some(flip), Expr::Heads(coins), p.n(0)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "コインを{n}回投げ、オモテの数×{n}ダメージ追加。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(Expr::Const(p.n(0)?)), v)?;
            let bonus = bonus_damage(mul(Expr::Heads(coins), p.n(1)?));
            damage(Some(flip), bonus)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::UntilTails, v)?;
            let bonus = bonus_damage(mul(Expr::Heads(coins), p.n(0)?));
            damage(Some(flip), bonus)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}×{n}ダメージ追加。",
        build: |p, _| {
            let bonus = bonus_damage(mul(p.count(0)?.expr(&p.params)?, p.n(0)?));
            damage(None, bonus)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチの{kind}全員にのっているダメカンの数×{n}ダメージ。",
        build: |p, v| {
            let (collect, all) = collect_kind(p, PokemonGroup::Bench(YOU), v)?;
            times(Some(collect), Expr::DamageCounters(all), p.n(0)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の{kind}全員についている{type}エネルギーの数×{n}ダメージ追加。",
        build: |p, v| {
            let (collect, all) = collect_kind(p, PokemonGroup::Field(YOU), v)?;
            let energies = Expr::EnergiesOf(all, p.params.energy_type(0)?);
            damage(Some(collect), bonus_damage(mul(energies, p.n(0)?)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}ぶんコインを投げ、オモテの数×{n}ダメージ。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(p.count(0)?.expr(&p.params)?), v)?;
            times(Some(flip), Expr::Heads(coins), p.n(0)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。",
        build: |p, v| {
            let unit = p.n(1)?;
            let discarded = discard_held(p, up_to(p.n(0)?), v)?;
            Ok(discarded.piece(|count| times_damage(count, unit), false))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{held}を好きなだけトラッシュし、その枚数×{n}ダメージ。",
        build: |p, v| {
            let unit = p.n(0)?;
            let discarded = discard_held(p, Selection::AnyNumber, v)?;
            Ok(discarded.piece(|count| times_damage(count, unit), false))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{held}をすべてトラッシュし、その枚数×{n}ダメージ。",
        build: |p, v| {
            let Held { from, filter } = p.held(0)?;
            let store = v.fresh()?;
            let unit = p.n(0)?;
            let collect = Effect::CollectCards {
                from,
                filter,
                store,
            };
            let discarded = Discarded::new(from, collect, store);
            Ok(discarded.piece(|count| times_damage(count, unit), false))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{held}を{n}枚までトラッシュし、その枚数×{n}ダメージ追加。",
        build: |p, v| {
            let unit = p.n(1)?;
            let discarded = discard_held(p, up_to(p.n(0)?), v)?;
            Ok(discarded.piece(|count| bonus_damage(mul(count, unit)), true))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。",
        build: |p, v| {
            let store = v.fresh()?;
            let look = look_at_hand(store);
            times(Some(look), Expr::CountOf(store, p.cards(0)?), p.n(0)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}×{n}ダメージぶん、このワザのダメージは小さくなる。",
        build: |p, _| {
            let less = minus_damage(mul(p.count(0)?.expr(&p.params)?, p.n(0)?));
            damage(None, less)
        },
        follow: Follow::Nothing,
    },
    // {n} はダメージの表記の数で、素点には表記を使う。
    Phrase {
        key: "{count}×{n}ダメージ。",
        build: |p, _| times(None, p.count(0)?.expr(&p.params)?, p.n(0)?),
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
        key: "このワザのダメージは弱点を計算しない。",
        build: |_, _| Ok(Piece::DamageRule(damage_weakness(WeaknessRule::NoWeakness))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザのダメージは抵抗力を計算しない。",
        build: |_, _| {
            Ok(Piece::DamageRule(damage_weakness(
                WeaknessRule::NoResistance,
            )))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザのダメージは、弱点・抵抗力と、ダメージを受けるポケモンにかかっている効果を計算しない。",
        build: |_, _| {
            Ok(Piece::DamageRule(
                without_weakness().and(ignoring_effects()),
            ))
        },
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
    Phrase {
        key: "このポケモンに{n}ダメージ。",
        build: |p, _| hit(Target::This, Expr::Const(p.n(0)?)),
        follow: Follow::Nothing,
    },
    // --- ワザを使える番と条件 ---
    Phrase {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。",
        build: |_, _| Ok(Piece::Usable(usable_on_first_turn())),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは、後攻プレイヤーの最初の番には使えない。",
        build: |_, _| usable(not(Cond::SecondPlayersFirstTurn)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。",
        build: |_, _| usable(Cond::SecondPlayersFirstTurn),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは、前の自分の番に、このポケモンが「{card_name}」を使っていなければ使えない。",
        build: |p, _| usable(used_last_turn(p, LastAttacker::This)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは使えない。",
        build: |_, _| Ok(Piece::Unusable),
        follow: Follow::Nothing,
    },
    // --- きぜつ。ダメージを使わないので、「ワザのダメージを受けてきぜつしたとき」の効果は働かない ---
    Phrase {
        key: "相手のバトルポケモンをきぜつさせる。",
        build: |_, _| {
            effect(Effect::KnockOut {
                target: Target::Active(OPPONENT),
            })
        },
        follow: Follow::Nothing,
    },
    // 相手のバトルポケモンが効果を受けなくても、自分のほうはきぜつする（公式 Q&A のコノヨザル
    // 「みちづれファイト」）。
    Phrase {
        key: "おたがいのバトルポケモンをきぜつさせる。",
        build: |_, _| {
            effect(Effect::seq([YOU, OPPONENT].map(|player| {
                Effect::KnockOut {
                    target: Target::Active(player),
                }
            })))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトル場の{kind}をきぜつさせる。",
        build: |p, _| {
            effect(Effect::when(
                has_kind(PokemonGroup::Active(OPPONENT), p.kind(0)?),
                Effect::KnockOut {
                    target: Target::Active(OPPONENT),
                },
            ))
        },
        follow: Follow::Nothing,
    },
    // 「相手のバトルポケモンが〜なら、」のあとにだけ置ける（NEEDS_CONDITION）。ダメカンの条件を、ワザの
    // ダメージを含めて判定するかが決まらないので、ダメージの表記の無いワザだけ。
    Phrase {
        key: "そのポケモンをきぜつさせる。",
        build: |_, _| {
            Ok(Piece::EffectWithoutPrinted(Effect::KnockOut {
                target: Target::Active(OPPONENT),
            }))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のポケモンを{n}匹選び、きぜつさせる。",
        build: |p, v| {
            let field = PokemonGroup::Field(OPPONENT);
            effect(knock_out_chosen(
                field,
                PokemonFilter::Any,
                p.n(0)?,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチの{kind}を{n}匹選び、きぜつさせる。",
        build: |p, v| {
            let [filter] = *p.kind(0)? else {
                return Err(BuildError::Unsupported("1 つの条件で表せる種類だけ"));
            };
            effect(knock_out_chosen(
                PokemonGroup::Bench(OPPONENT),
                filter,
                p.n(0)?,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ダメカンが{n}個のっている相手のポケモンを{n}匹選び、きぜつさせる。",
        build: |p, v| {
            let filter = PokemonFilter::WithDamageCounters(p.n(0)?);
            effect(knock_out_chosen(
                PokemonGroup::Field(OPPONENT),
                filter,
                p.n(1)?,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいの場のポケモン（このポケモンをのぞく）の中から、残りHPが一番少ないポケモンを{n}匹選び、きぜつさせる。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let least = PokemonFilter::LeastRemainingHpExceptThis;
            effect(knock_out_chosen(
                PokemonGroup::BothFields,
                least,
                1,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "残りHPが「{n}」以下の相手のポケモン全員を、それぞれきぜつさせる。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(OPPONENT),
                    filter: PokemonFilter::RemainingHpAtMost(Hp(p.n(0)?)),
                    store,
                },
                Effect::KnockOut {
                    target: Target::Chosen(store),
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // 受けた効果なので、ベンチにもどるか進化すれば消える（公式 Q&A のオトスパス「じわじわおとす」）。
    Phrase {
        key: "次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。",
        build: |_, _| {
            effect(Effect::Listen {
                target: Target::Active(OPPONENT),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Opponent),
                    effect: Effect::KnockOut {
                        target: Target::This,
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            })
        },
        follow: Follow::Nothing,
    },
    // プレイヤーが受けるので、きぜつしたポケモンが効果を受けなくても多くとる。
    Phrase {
        key: MORE_PRIZES,
        build: |p, _| {
            let opponents = FieldFilter::new(Whose::Opponent, Position::Any);
            let when = KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(opponents),
                effect: ContinuousEffect::PrizesTaken {
                    amount: more_prizes(p)?,
                    when,
                },
                duration: Duration::ThisTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の自分の番、このワザを受けたポケモンがきぜつしたとき、サイドを{n}枚多くとる。",
        build: |p, _| {
            let more = ContinuousEffect::PrizesTaken {
                amount: more_prizes(p)?,
                when: KnockOutCondition::Any,
            };
            lasting(Target::Active(OPPONENT), more, Duration::OwnNextTurn)
        },
        follow: Follow::Nothing,
    },
    // --- 山札から進化。時期の制限は書かれていないので、最初の番や出したばかりのポケモンでもよい
    // （公式 Q&A のワザマシン エヴォリューション） ---
    Phrase {
        key: "このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(shuffled(evolve_this(CardZone::Deck, v)?))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の場のポケモン{n}匹から進化するカードを、自分の山札から{n}枚選び、そのポケモンにのせて進化させる。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            only_one(p.n(1)?)?;
            effect(shuffled(evolve_own_field(|filter| filter, v)?))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分のベンチポケモン全員からそれぞれ進化するカードを、自分の山札から{n}枚ずつ選び、それぞれにのせて進化させる。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let bench = v.fresh()?;
            effect(shuffled(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Bench(YOU),
                    store: bench,
                },
                evolve_each(bench, v)?,
            ])))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の{kind}を{n}匹まで選び、そのポケモンから進化するカードを、自分の山札から{n}枚ずつ選び、それぞれにのせて進化させる。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let [filter] = *p.kind(0)? else {
                return Err(BuildError::Unsupported("1 つの条件で表せる種類だけ"));
            };
            let chosen = v.fresh()?;
            effect(shuffled(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: YOU,
                    from: PokemonGroup::Field(YOU),
                    filter,
                    selection: up_to(p.n(0)?),
                    store: chosen,
                },
                evolve_each(chosen, v)?,
            ])))
        },
        follow: Follow::Shuffle,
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
    // 数は、その特殊状態にした効果が決める（上級ガイド p.59〜60）。
    Phrase {
        key: "このどくでのせるダメカンの数は{n}個になる。",
        build: |p, _| {
            let count = condition_counters(p)?;
            Ok(Piece::ConditionCounters(SpecialCondition::Poisoned, count))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このこんらんでのせるダメカンの数は{n}個になる。",
        build: |p, _| {
            let count = condition_counters(p)?;
            Ok(Piece::ConditionCounters(SpecialCondition::Confused, count))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "新しく出てきたポケモンを{condition}にする。",
        build: |p, _| {
            effect(Effect::apply_condition(
                Target::Active(OPPONENT),
                p.params.condition(0)?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンの特殊状態を、すべて回復する。",
        build: |_, _| {
            effect(Effect::RecoverConditions {
                target: Target::This,
            })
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
        key: "自分のベンチの{kind}{n}匹のHPを「{n}」回復する。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let store = v.fresh()?;
            let damaged = field::damaged(usage::single_kind(p, 0)?)?;
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Bench(YOU), damaged, 1, store),
                Effect::Heal {
                    target: Target::Chosen(store),
                    amount: Expr::Const(p.n(1)?),
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // のせる側だけが防がれるので、取り除いてからのせる（上級ガイド p.28）。
    Phrase {
        key: "自分のベンチの{kind}を{n}匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (from, removed) = (v.fresh()?, v.fresh()?);
            let kind = PokemonFilter::WithTag(p.tag(0)?);
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Bench(YOU), kind, 1, from),
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(from),
                    count: Expr::DamageCounters(Target::Chosen(from)),
                    store: removed,
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(OPPONENT),
                    count: Expr::Count(removed),
                },
            ]))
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
    Phrase {
        key: "次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。",
        build: |_, _| no_damage_from(AttackerKind::Basic),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンはたねポケモン（無色ポケモンをのぞく）からワザのダメージを受けない。",
        build: |_, _| no_damage_from(AttackerKind::BasicExceptColorless),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンは進化ポケモンからワザのダメージを受けない。",
        build: |_, _| no_damage_from(AttackerKind::Evolved),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンは相手のポケモンが使うワザの効果を受けない。",
        build: |_, _| {
            let no_effects = ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon);
            lasting(Target::This, no_effects, Duration::OpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンの弱点は、すべてなくなる。",
        build: |_, _| {
            let no_weakness = ContinuousEffect::NoWeakness;
            lasting(Target::This, no_weakness, Duration::OpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の自分の番、このポケモンはにげられない。",
        build: |_, _| {
            let cannot = ContinuousEffect::Cannot(PokemonAction::Retreat);
            lasting(Target::This, cannot, Duration::OwnNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?);
            lasting(Target::This, more, Duration::OwnNextTurn)
        },
        follow: Follow::Nothing,
    },
    // 「このワザを受けたポケモン」は、ワザのダメージを与えた相手のバトルポケモン。
    Phrase {
        key: "次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::DamageTaken {
                amount: p.params.signed(0)?,
                when: DamageCondition::Always,
            };
            lasting(Target::Active(OPPONENT), more, Duration::OwnNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーが、無色エネルギー{n}個ぶん多くなる。",
        build: |p, _| {
            let more = i8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("エネルギーの数が多すぎる"))?;
            let cost = ContinuousEffect::AttackCost(more);
            lasting(Target::Active(OPPONENT), cost, Duration::OpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このワザを受けた{kind}は、ワザが使えない。",
        build: |p, _| {
            let cannot = ContinuousEffect::Cannot(PokemonAction::Attack);
            effect(Effect::when(
                has_kind(PokemonGroup::Active(OPPONENT), p.kind(0)?),
                continuous(
                    Target::Active(OPPONENT),
                    cannot,
                    Duration::OpponentsNextTurn,
                ),
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを1回投げる。",
        build: |_, _| {
            let coin = ContinuousEffect::AttackNeedsHeads;
            lasting(Target::Active(OPPONENT), coin, Duration::OpponentsNextTurn)
        },
        follow: Follow::RequiredNote(TAILS_FAILS_NOTE),
    },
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
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    // スタジアムも手札からしか出せないので、「出せない」は、手札から使えないことと同じ。
    Phrase {
        key: "次の相手の番、相手は手札から特殊エネルギーを出してつけられず、スタジアムも出せない。",
        build: |_, _| {
            let forbid = |effect| Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Players(Whose::Own),
                effect,
                duration: Duration::OpponentsNextTurn,
                per: None,
            };
            effect(Effect::seq([
                forbid(ContinuousEffect::CannotAttachSpecialEnergy),
                forbid(ContinuousEffect::CannotPlay(TrainerKind::Stadium)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、相手は手札からサポートを出して使えない。",
        build: |_, _| {
            effect(Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    // --- 山札、手札、トラッシュ ---
    Phrase {
        key: "自分の山札を下から{n}枚引く。",
        build: |p, _| {
            effect(Effect::DrawFromBottom {
                player: YOU,
                count: Expr::Const(p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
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
            effect(Effect::Draw {
                player: YOU,
                count: short_of(p.n(0)?),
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
    // 選んで動かすので、受けないポケモンは選べて、何も起きない（上級ガイド p.22、28）。
    Phrase {
        key: "相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。",
        build: |p, v| return_bench_to_deck(p.n(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。",
        build: |p, v| return_bench_to_deck(p.n(0)?, v),
        follow: Follow::Nothing,
    },
    // きぜつではないので、サイドはとられない。
    Phrase {
        key: "相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |_, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(OPPONENT),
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
    Phrase {
        key: "さらに{n}枚トラッシュする。",
        build: |p, v| {
            let n = p.n(0)?;
            match v.discarded_from {
                Some(CardZone::Deck) => effect(mill_opponent(Expr::Const(n), v)?),
                Some(CardZone::Hand) => effect(opponent_discards(n, v)?),
                Some(CardZone::Discard | CardZone::LostZone) | None => {
                    Err(BuildError::Unsupported("前の文でトラッシュしていない"))
                }
            }
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            v.discarded_from = Some(CardZone::Deck);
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
        key: "自分の山札から{cards}を好きなだけ選び、ベンチに出す。",
        build: |p, v| search(p, Selection::AnyNumber, Destination::Bench, false, v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、{to}に好きなようにつける。",
        build: |p, v| {
            let SlotValue::To(to, among) = *p.slot(1)? else {
                return Err(BuildError::Unsupported("{to} ではない変数を引いた"));
            };
            let selection = up_to(p.n(0)?);
            let attach = attach_freely_among(CardZone::Deck, p, selection, to, among, v)?;
            effect(shuffled_if_attached(attach))
        },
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
            effect(shuffled_if_attached(attach))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。",
        build: |p, v| {
            let to = PokemonGroup::Bench(YOU);
            let attach = attach_freely_from(CardZone::Deck, p, up_to(p.n(0)?), to, v)?;
            effect(shuffled_if_attached(attach))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚選び、{mine}につける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (filter, to) = (energy_filter(p, 0)?, p.mine(1)?);
            effect(shuffled_if_attached(attach_chosen(
                own_deck(),
                filter,
                exactly(1),
                to,
                v,
            )?))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let (filter, to) = (energy_filter(p, 0)?, p.mine(1)?);
            let attach = attach_chosen(own_deck(), filter, up_to(p.n(0)?), to, v)?;
            effect(shuffled_if_attached(attach))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "{pile}から{cards}を{n}枚選び、{mine}につける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(attach_from_pile(p, exactly(1), v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            effect(attach_from_pile(p, up_to(p.n(0)?), v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。",
        build: |p, v| effect(attach_to_this(CardZone::Discard, p, up_to(p.n(0)?), v)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から{cards}を{n}枚選び、このポケモンにつける。",
        build: |p, v| effect(attach_to_this(CardZone::Hand, p, exactly(p.n(0)?), v)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let to = PokemonGroup::Field(YOU);
            effect(attach_freely_from(
                CardZone::Hand,
                p,
                Selection::AnyNumber,
                to,
                v,
            )?)
        },
        follow: Follow::Nothing,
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
            v.discarded_from = Some(CardZone::Hand);
            effect(opponent_discards(p.n(0)?, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札を{n}枚トラッシュする。",
        build: |p, v| {
            let selection = exactly(p.n(0)?);
            let discard = Destination::Discard;
            effect(move_chosen(
                hand_of(YOU),
                CardFilter::Any,
                selection,
                discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    // 手札が無くても引く（「その後」ではないので、前の部分を行えなくてもよい。上級ガイド p.17）。
    Phrase {
        key: "自分の手札をすべてトラッシュし、山札を{n}枚引く。",
        build: |p, v| {
            effect(Effect::seq([
                discard_all(hand_of(YOU), CardFilter::Any, v.fresh()?),
                Effect::Draw {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見る。",
        build: |_, v| effect(look_at_hand(v.fresh()?)),
        follow: Follow::Nothing,
    },
    // 見えない手札から選ぶので、選ぶ前にすべて見る。
    Phrase {
        key: "相手の手札を見て、その中からカードを{n}枚選び、トラッシュする。",
        build: |p, v| {
            let selection = exactly(p.n(0)?);
            let discard = Destination::Discard;
            effect(move_chosen(
                hand_of(OPPONENT),
                CardFilter::Any,
                selection,
                discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札からオモテを見ないで{n}枚選び、トラッシュする。",
        build: |p, v| effect(discard_unseen(Expr::Const(p.n(0)?), v)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。",
        build: |p, v| effect(return_unseen(Expr::Const(p.n(0)?), v)?),
        follow: Follow::Nothing,
    },
    // --- オモテの数だけ行う効果 ---
    Phrase {
        key: "{coins}オモテの数ぶん、相手の手札からオモテを見ないで選び、トラッシュする。",
        build: |p, v| by_heads(p, v, discard_unseen),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{coins}オモテの数ぶん、相手の手札からオモテを見ないで選び、そのカードのオモテを見て、相手の山札にもどして切る。",
        build: |p, v| by_heads(p, v, return_unseen),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{coins}オモテの数ぶん、自分の山札を引く。",
        build: |p, v| by_heads(p, v, |count, _| Ok(Effect::Draw { player: YOU, count })),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{coins}オモテの数ぶん、相手の山札を上からトラッシュする。",
        build: |p, v| by_heads(p, v, mill_opponent),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "コインを{n}回投げ、オモテの数×{n}枚ぶん、相手の山札を上からトラッシュする。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(Expr::Const(p.n(0)?)), v)?;
            let mill = mill_opponent(mul(Expr::Heads(coins), p.n(1)?), v)?;
            effect(Effect::seq([flip, mill]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{coins}オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、トラッシュする。",
        build: |p, v| {
            by_heads(p, v, |count, v| {
                let target = Target::Active(OPPONENT);
                let selection = Selection::Units(count);
                Ok(Effect::discard_energy(target, selection, v.fresh()?))
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "コインを{n}回投げ、ウラの数ぶん、このポケモンについているエネルギーを選び、トラッシュする。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(Expr::Const(p.n(0)?)), v)?;
            let selection = Selection::Units(Expr::Tails(coins));
            let discard = Effect::discard_energy(Target::This, selection, v.fresh()?);
            effect(Effect::seq([flip, discard]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{coins}オモテの数ぶんまで、自分のトラッシュから{cards}を選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let filter = p.cards(1)?;
            by_heads(p, v, |count, v| {
                Ok(Effect::take_cards(
                    CardZone::Discard,
                    filter,
                    Selection::UpTo(count),
                    Destination::Hand,
                    v.fresh()?,
                ))
            })
        },
        follow: Follow::Nothing,
    },
    // --- どうぐとスタジアム ---
    Phrase {
        key: "相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。",
        build: |_, v| {
            let tools = CardSource::Tools(Target::Active(OPPONENT));
            effect(discard_all(tools, CardFilter::Any, v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "場に出ているスタジアムをトラッシュする。",
        build: |_, v| {
            effect(discard_all(
                CardSource::Stadium,
                CardFilter::Any,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    // --- エネルギー ---
    // ワザを使うプレイヤーが選ぶ。相手のポケモンについているエネルギーも同じ。
    Phrase {
        key: "{who}についているエネルギーを{n}個選び、トラッシュする。",
        build: |p, v| match p.who(0)? {
            Who::Fixed(target @ (Target::This | Target::Active(_))) => {
                effect(Effect::discard_energy(target, units(p.n(0)?), v.fresh()?))
            }
            Who::Fixed(_) | Who::ChooseOne(_) => {
                Err(BuildError::Unsupported("1 匹に決まるポケモンだけ"))
            }
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{who}についている{energy_kind}を{n}個選び、トラッシュする。",
        build: |p, v| match p.who(0)? {
            Who::Fixed(target @ (Target::This | Target::Active(_))) => {
                let from = CardSource::Attached(target);
                let selection = units(p.n(0)?);
                let discard = Destination::Discard;
                effect(move_chosen(from, p.cards(1)?, selection, discard, v)?)
            }
            Who::Fixed(_) | Who::ChooseOne(_) => {
                Err(BuildError::Unsupported("1 匹に決まるポケモンだけ"))
            }
        },
        follow: Follow::Nothing,
    },
    // --- ほかのポケモンのワザを使う ---
    Phrase {
        key: "相手のバトルポケモンが持っているワザを{n}つ選び、このワザとして使う。",
        build: |p, v| copy_attack(p, PokemonGroup::Active(OPPONENT), PokemonFilter::Any, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンが持つワザを{n}つ選び、このワザとして使う。",
        build: |p, v| copy_attack(p, PokemonGroup::Active(OPPONENT), PokemonFilter::Any, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトル場の{kind}が持つワザを{n}つ選び、このワザとして使う。",
        build: |p, v| {
            let kind = PokemonFilter::WithTag(p.tag(0)?);
            copy_attack(p, PokemonGroup::Active(OPPONENT), kind, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンが持っているワザを{n}つ選び、このワザとして使う。",
        build: |p, v| copy_attack(p, PokemonGroup::Field(OPPONENT), PokemonFilter::Any, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンが持つワザを{n}つ選び、このワザとして使う。",
        build: |p, v| copy_attack(p, PokemonGroup::Field(OPPONENT), PokemonFilter::Any, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチの{kind}が持つワザを{n}つ選び、このワザとして使う。",
        build: |p, v| {
            let kind = PokemonFilter::WithTag(p.tag(0)?);
            copy_attack(p, PokemonGroup::Bench(YOU), kind, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについている{energy}を{n}個選び、ベンチポケモンにつけ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(move_to_bench(p, units(1), v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについている{energy}を{n}個選び、ベンチポケモン{n}匹につけ替える。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            effect(move_to_bench(p, units(p.n(0)?), v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについているエネルギーをすべて、ベンチポケモン{n}匹につけ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store,
                },
                attach_to_one(store, PokemonGroup::Bench(YOU), v)?,
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについているエネルギーを{n}個選び、山札にもどして切る。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: units(p.n(0)?),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::DeckTop,
                },
                shuffle_if_any(YOU, store),
            ]))
        },
        follow: Follow::Nothing,
    },
    // 2 個ついていれば、1 個だけを選ぶことはできない（公式 Q&A のフライゴン「デザートウインド」）。
    Phrase {
        key: "相手のバトルポケモンについているエネルギーを{n}個選び、相手の山札にもどして切る。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::Active(OPPONENT)),
                    filter: CardFilter::Any,
                    selection: units(p.n(0)?),
                    store,
                },
                return_and_shuffle(OPPONENT, store),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンについているエネルギーを{n}個選び、相手の手札にもどす。",
        build: |p, v| {
            let from = CardSource::Attached(Target::Active(OPPONENT));
            let selection = units(p.n(0)?);
            effect(move_chosen(
                from,
                CardFilter::Any,
                selection,
                Destination::Hand,
                v,
            )?)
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
                    selection: units(p.n(0)?),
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
        key: "相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_, v| effect(Effect::switch_opponent_active(v.fresh()?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンと、ついているすべてのカードを、山札にもどして切る。",
        build: |_, v| return_this_to_deck(v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_, v| return_this_to_deck(v),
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
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた",
        build: |_| Ok(knocked_out_by_attack(PokemonFilter::Any)),
    },
    Condition {
        key: "前の相手の番に、ワザのダメージで、自分の{kind}がきぜつしていた",
        build: |p| Ok(any_kind(p.kind(0)?, knocked_out_by_attack)),
    },
    Condition {
        key: "このワザのダメージで、相手のポケモンがきぜつした",
        build: |_| Ok(Cond::KnockedOutByThisAttack(OPPONENT)),
    },
    Condition {
        key: "後攻プレイヤーの最初の番",
        build: |_| Ok(Cond::SecondPlayersFirstTurn),
    },
    Condition {
        key: "この番、手札から{cards}を出して使っていた",
        build: played,
    },
    Condition {
        key: "この番に、手札から{cards}を出して使っていた",
        build: played,
    },
    Condition {
        key: "この番、手札から「{card_name}」を出して使っていた",
        build: played_named,
    },
    Condition {
        key: "この番に、手札から「{card_name}」を出して使っていた",
        build: played_named,
    },
    Condition {
        key: "この番、手札から「{card_name}」を出して使っていない",
        build: |p| Ok(not(played_named(p)?)),
    },
    Condition {
        key: "この番、このポケモンが「{card_name}」から進化していた",
        build: evolved_from,
    },
    Condition {
        key: "この番に、このポケモンが「{card_name}」から進化していた",
        build: evolved_from,
    },
    Condition {
        key: "この番、このポケモンが「{card_name}」から進化していない",
        build: |p| Ok(not(evolved_from(p)?)),
    },
    Condition {
        key: "この番、このポケモンに進化していた",
        build: |_| Ok(Cond::Evolved(Target::This)),
    },
    Condition {
        key: "自分がすでにVSTARパワーを使っていた",
        build: |_| Ok(Cond::VstarPowerUsed(PlayerSpec::You)),
    },
    Condition {
        key: "相手がすでにVSTARパワーを使っていた",
        build: |_| Ok(Cond::VstarPowerUsed(PlayerSpec::Opponent)),
    },
    Condition {
        key: "この番、手札からこのポケモンに「ポケモンのどうぐ」をつけていた",
        build: |_| Ok(Cond::ToolAttachedFromHand(Target::This)),
    },
    Condition {
        key: "この番、このポケモンのHPを回復していた",
        build: |_| Ok(Cond::Healed(Target::This)),
    },
    Condition {
        key: "前の自分の番に、このポケモンが「{card_name}」を使っていた",
        build: |p| used_last_turn(p, LastAttacker::This),
    },
    Condition {
        key: "前の自分の番、このポケモンが「{card_name}」を使っていた",
        build: |p| used_last_turn(p, LastAttacker::This),
    },
    Condition {
        key: "前の自分の番に、自分のポケモンが「{card_name}」を使っていた",
        build: |p| used_last_turn(p, LastAttacker::Any),
    },
    Condition {
        key: "前の自分の番、このポケモン以外の{kind}がワザを使っていた",
        build: |p| {
            Ok(Cond::AttackedLastTurn {
                player: YOU,
                user: LastAttacker::OtherWithTag(p.tag(0)?),
                attack: None,
            })
        },
    },
    // 数がちょうど同じときだけ（公式 Q&A のメガアブソルex「デスピリオド」）。
    Condition {
        key: "相手のバトルポケモンにのっているダメカンが{n}個",
        build: |p| {
            Ok(Cond::Compare(
                Expr::DamageCounters(Target::Active(OPPONENT)),
                Cmp::Eq,
                Expr::Const(p.n(0)?),
            ))
        },
    },
    Condition {
        key: "相手のバトルポケモンに特殊エネルギーがついている",
        build: |_| {
            Ok(at_least_one(Expr::CardsMatching {
                from: CardSource::Attached(Target::Active(OPPONENT)),
                filter: special_energy(),
            }))
        },
    },
    Condition {
        key: "{who}にダメカンがのっている",
        build: |p| match p.who(0)? {
            Who::Fixed(Target::Bench(YOU)) => Ok(every_benched_is_damaged()),
            Who::Fixed(_) | Who::ChooseOne(_) => Ok(at_least_one(Expr::DamageCounters(fixed(p)?))),
        },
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
    Condition {
        key: "この番、このポケモンがベンチからバトル場に出ていた",
        build: |_| Ok(Cond::MovedFromBench(Target::This)),
    },
    Condition {
        key: "この番、このポケモンがベンチからバトル場に出ていない",
        build: |_| Ok(not(Cond::MovedFromBench(Target::This))),
    },
    Condition {
        key: "この番に、このポケモンのHPを回復していた",
        build: |_| Ok(Cond::Healed(Target::This)),
    },
    Condition {
        key: "{who}にダメカンが{n}個以上のっている",
        build: |p| {
            Ok(Cond::Compare(
                Expr::DamageCounters(fixed(p)?),
                Cmp::Ge,
                Expr::Const(p.n(0)?),
            ))
        },
    },
    Condition {
        key: "{who}が特殊状態",
        build: |p| Ok(Cond::InCondition(fixed(p)?, None)),
    },
    Condition {
        key: "{who}が{condition}",
        build: |p| Ok(Cond::InCondition(fixed(p)?, Some(condition(p)?))),
    },
    Condition {
        key: "{who}が{condition}でない",
        build: |p| Ok(not(Cond::InCondition(fixed(p)?, Some(condition(p)?)))),
    },
    Condition {
        key: "相手のバトルポケモンが{kind}",
        build: |p| Ok(has_kind(PokemonGroup::Active(OPPONENT), p.kind(0)?)),
    },
    Condition {
        key: "相手のバトルポケモンが{kind}でない",
        build: |p| Ok(not(has_kind(PokemonGroup::Active(OPPONENT), p.kind(0)?))),
    },
    Condition {
        key: "相手の場に{kind}がいる",
        build: |p| Ok(has_kind(PokemonGroup::Field(OPPONENT), p.kind(0)?)),
    },
    Condition {
        key: "名前に「伝説」とつくスタジアムが場に出ている",
        build: |_| {
            Ok(at_least_one(Expr::CardsMatching {
                from: CardSource::Stadium,
                filter: CardFilter::NameContains(name_part("伝説")?),
            }))
        },
    },
    Condition {
        key: "自分のベンチに{kind}がいる",
        build: |p| Ok(has_kind(PokemonGroup::Bench(YOU), p.kind(0)?)),
    },
    Condition {
        key: "自分のベンチに「{card_name}」がいない",
        build: |p| {
            Ok(not(Cond::has_pokemon(
                PokemonGroup::Bench(YOU),
                PokemonFilter::SameName(p.params.card(0)?),
            )))
        },
    },
    Condition {
        key: "{who}に「ポケモンのどうぐ」がついている",
        build: |p| Ok(at_least_one(all_cards(CardSource::Tools(fixed(p)?)))),
    },
    Condition {
        key: "このポケモンに特殊エネルギーがついている",
        build: |_| {
            Ok(at_least_one(Expr::CardsMatching {
                from: CardSource::Attached(Target::This),
                filter: special_energy(),
            }))
        },
    },
    Condition {
        key: "場にスタジアムが出ている",
        build: |_| Ok(at_least_one(all_cards(CardSource::Stadium))),
    },
    Condition {
        key: "場に自分のスタジアムが出ている",
        build: |_| Ok(at_least_one(all_cards(CardSource::StadiumOf(YOU)))),
    },
    Condition {
        key: "場にスタジアムが出ていない",
        build: |_| Ok(not(at_least_one(all_cards(CardSource::Stadium)))),
    },
    Condition {
        key: "自分の手札が1枚もない",
        build: |_| Ok(not(at_least_one(hand(YOU)))),
    },
    Condition {
        key: "自分の手札が{n}枚でない",
        build: |p| Ok(Cond::Compare(hand(YOU), Cmp::Ne, Expr::Const(p.n(0)?))),
    },
    Condition {
        key: "自分の手札と相手の手札が同じ枚数でない",
        build: |_| Ok(Cond::Compare(hand(YOU), Cmp::Ne, hand(OPPONENT))),
    },
    Condition {
        key: "相手のサイドの残り枚数が{n}枚",
        build: |p| Ok(prizes_are(p.n(0)?)),
    },
    Condition {
        key: "相手のサイドの残り枚数が{n}枚・{n}枚でない",
        build: |p| {
            Ok(not(Cond::Or(vec![
                prizes_are(p.n(0)?),
                prizes_are(p.n(1)?),
            ])))
        },
    },
];

/// 「自分のベンチポケモン全員にダメカンがのっている」。ベンチに 1 匹もいなければ満たさない（公式 Q&A の
/// ジジーロン「げきこうほう」）。
fn every_benched_is_damaged() -> Cond {
    let bench = Expr::PokemonCount(Target::Bench(YOU));
    let damaged = Expr::PokemonMatching {
        from: PokemonGroup::Bench(YOU),
        filter: PokemonFilter::Damaged,
    };
    Cond::And(vec![
        at_least_one(bench.clone()),
        Cond::Compare(damaged, Cmp::Eq, bench),
    ])
}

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

pub(crate) fn hand(player: PlayerSpec) -> Expr {
    Expr::CardsIn {
        player,
        zone: CardZone::Hand,
    }
}

/// 特殊状態にした効果が決める、のせるダメカンの数。
fn condition_counters(p: &Bound) -> Result<u8, BuildError> {
    u8::try_from(p.n(0)?).map_err(|_| BuildError::Unsupported("ダメカンの数が多すぎる"))
}

pub(crate) fn condition(p: &Bound) -> Result<SpecialCondition, BuildError> {
    Ok(p.params.condition(0)?)
}

pub(crate) fn all_cards(from: CardSource) -> Expr {
    Expr::CardsMatching {
        from,
        filter: CardFilter::Any,
    }
}

fn prizes_are(n: u16) -> Cond {
    Cond::Compare(Expr::PrizesRemaining(OPPONENT), Cmp::Eq, Expr::Const(n))
}

pub(crate) fn not(cond: Cond) -> Cond {
    Cond::Not(Box::new(cond))
}

pub(crate) fn at_least_one(count: Expr) -> Cond {
    Cond::Compare(count, Cmp::Ge, Expr::Const(1))
}

pub(crate) fn at_most(count: Expr, n: u16) -> Cond {
    Cond::Compare(count, Cmp::Le, Expr::Const(n))
}

/// 条件を満たせば 1、満たさなければ 0 になる式（「〜なら、{n}ダメージ追加」の量に掛ける）。
/// 数を比べる条件は、式は 0 以上で、引き算は 0 で止まる（[`Expr::Sub`]）ことを使って計算で表し、
/// ほかの条件は [`Expr::Holds`] で表す。
pub(crate) fn indicator(cond: &Cond) -> Expr {
    let one = || Box::new(Expr::Const(1));
    let min1 = |e: Expr| Expr::Min(Box::new(e), one());
    // a > b
    let greater = |a: Expr, b: Expr| min1(Expr::Sub(Box::new(a), Box::new(b)));
    let plus1 = |e: Expr| Expr::Add(Box::new(e), one());
    let not = |e: Expr| Expr::Sub(one(), Box::new(e));
    match cond {
        Cond::Compare(a, cmp, b) => {
            let (a, b) = (a.clone(), b.clone());
            match cmp {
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
            }
        }
        Cond::Not(inner) => not(indicator(inner)),
        Cond::And(_)
        | Cond::Or(_)
        | Cond::KnockedOutLastTurn(_)
        | Cond::KnockedOutLastTurnWhere { .. }
        | Cond::KnockedOutByThisAttack(_)
        | Cond::FirstTurnOf(_)
        | Cond::SameNameMayRemain(_)
        | Cond::SecondPlayersFirstTurn
        | Cond::PlayedThisTurn(..)
        | Cond::AttackedLastTurn { .. }
        | Cond::EvolvedFrom(..)
        | Cond::HasPreEvolution(_)
        | Cond::ToolAttachedFromHand(_)
        | Cond::Evolved(_)
        | Cond::MovedFromBench(_)
        | Cond::MovedFromBenchLastTurn(_)
        | Cond::RetreatedLastTurn(_)
        | Cond::DamagedInActive(_)
        | Cond::AttackCoinTails(_)
        | Cond::Healed(_)
        | Cond::InCondition(..)
        | Cond::EnergiesOverCost(_)
        | Cond::EnergiesOverCostOfEach(_)
        | Cond::HasEnergyFor(_)
        | Cond::IsActive(_)
        | Cond::Resists(..)
        | Cond::WeakToTypeOf(..)
        | Cond::HandsShareName
        | Cond::OpponentIsAffected
        | Cond::Matches(..)
        | Cond::UsedAbilityNamed(..)
        | Cond::VstarPowerUsed(_)
        | Cond::GxAttackUsed(_)
        | Cond::UnderEffectThisTurn { .. }
        | Cond::GxAttackedLastTurn(_) => Expr::Holds(Box::new(cond.clone())),
    }
}

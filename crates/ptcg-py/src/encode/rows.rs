//! 盤面、行動、受けている効果の配列の列。

use ptcg_engine::{EnergyType, Provides};

use super::schema::Meaning::{Card, Category, Entity, Flag, Key, Number};
use super::schema::{Column, row};
use super::vocabulary as v;

row! {
    /// 対戦全体。1 つの観測に 1 行。
    GlobalRow {
        turn: Number, "番の数。準備の間は 0";
        turn_side: Category(v::SIDE), "番を行っているプレイヤー";
        first_side: Category(v::SIDE), "先攻のプレイヤー";
        in_checkup: Flag, "番の後のポケモンチェックの中か";
        extra_turn: Flag, "この番が終わったら、同じプレイヤーがもう 1 回番を行うか";
        energy_attached: Flag, "この番に、手札のエネルギーをつけたか";
        retreated: Flag, "この番に、にげたか";
        supporter_played: Flag, "この番に、サポートを使ったか";
        stadium_played: Flag, "この番に、スタジアムを出したか";
        stadium_effect_used: Flag, "この番に、スタジアムの番ごとに 1 回の効果を使ったか";
        stadium_effect_card: Card, "そのスタジアム。今見えなければ 0";
        stadium_turned: Flag, "場のスタジアムを、上側に書かれた効果を相手に向けて出したか。どちらが出したかは entities の行で分かる";
        tiebreaks: Number, "始めたタイブレークの数";
        own_hand: Number, "自分の手札の枚数";
        own_deck: Number, "自分の山札の枚数";
        own_prizes: Number, "自分のサイドの枚数";
        own_discard: Number, "自分のトラッシュの枚数";
        own_lost_zone: Number, "自分のロストゾーンの枚数";
        own_bench: Number, "自分のベンチのポケモンの数";
        own_bench_capacity: Number, "自分のベンチの枠の数";
        own_has_basic: Category(v::ANSWER), "準備で、自分がたねポケモンがあると伝えたか";
        own_mulligans: Number, "自分が手札を引き直した回数";
        opponent_hand: Number, "相手の手札の枚数";
        opponent_deck: Number, "相手の山札の枚数";
        opponent_prizes: Number, "相手のサイドの枚数";
        opponent_discard: Number, "相手のトラッシュの枚数";
        opponent_lost_zone: Number, "相手のロストゾーンの枚数";
        opponent_bench: Number, "相手のベンチのポケモンの数";
        opponent_bench_capacity: Number, "相手のベンチの枠の数";
        opponent_has_basic: Category(v::ANSWER), "準備で、相手がたねポケモンがあると伝えたか";
        opponent_mulligans: Number, "相手が手札を引き直した回数";
        decision: Category(v::DECISION), "何を決める判断か。答える判断が無ければ 0";
        decision_prompt: Category(v::PROMPT), "EffectChoice で、何を選ぶか";
        decision_purpose: Category(v::PURPOSE), "選んだものの使いみち。EffectChoice でカードかポケモンかワザを選ぶときと、UseCost、RetreatEnergy、TakePrize、きぜつしたポケモンの行き先を選ぶ TriggerOrder で出し、ほかは 0。効果から分からなければ Unknown";
        decision_purpose_amount: Number, "使いみちの、1 匹ごとの量（ダメージの素点、ダメカンの数、回復する HP）。決まっていないか、量が無ければ -1";
        decision_purpose_second: Category(v::PURPOSE), "2 つ目の使いみち。無ければ 0";
        decision_purpose_third: Category(v::PURPOSE), "3 つ目の使いみち。無ければ 0";
        decision_remaining: Number, "これから選ぶものも含めた、のせるダメカンか、個数で選ぶエネルギーの残りの数。ほかでは -1";
        decision_reason: Category(v::NEW_ACTIVE), "NewActive で、出す理由";
        decision_timing: Category(v::TIMING), "TriggerOrder で、効果が働く時期";
        decision_number: Number, "判断に付く数（引ける枚数、エネルギーの数、とる枚数、トラッシュする枚数、効果の数、投げなおす前のオモテの数）。サイドを選ぶ判断では、自分のサイドなら 0、相手のサイドなら 1";
        decision_coins: Number, "ワザのコインを投げなおすかの判断で、投げた数。ほかでは 0";
        decision_source: Entity, "UseCost と EffectChoice で、効果の出どころ";
        decision_source_card: Card, "decision_source のカード";
        decision_name: Card, "Hp で、伝えられた名前。その名前のポケモンのうち、ID がいちばん小さいカードで表し、どのカードかは分からない。ほかでは 0";
        picked: Number, "1 つずつ選ぶ判断で、もう選んだ数";
        min_picks: Number, "1 つずつ選ぶ判断で、選ぶ数の最小";
        max_picks: Number, "1 つずつ選ぶ判断で、選ぶ数の最大";
        effect_picker: Category(v::SIDE), "効果の中で 1 つずつ選んでいる途中のプレイヤー。相手のこともある";
        effect_picked: Number, "effect_picker がもう選んだ数。何を選んだかは entities の picked。相手が伏せて選んでいれば、数だけが分かる";
        first_attack: Flag, "この番の 1 回目のワザの途中か。ワザを 2 回連続で使えるポケモンなら、このあとにもう 1 回使える";
    }
}

row! {
    /// 見えているカード 1 枚。裏向きのポケモンも 1 行にする。
    EntityRow {
        card: Card, "カード。裏向きのポケモンは 0";
        side: Category(v::SIDE), "どちらのプレイヤーの領域か";
        zone: Category(v::ZONE), "領域。ポケモンに重なるカードは、その役割";
        slot: Number, "領域か、付いているポケモンの中の順。山札は上から。サイドは、とる行動の number と同じ数え方。順を知らなければ -1";
        slot_min: Number, "slot でありうる最小。slot が分かれば同じ。手がかりが無ければ -1。同じ範囲のカードは、範囲の中のどこか";
        slot_max: Number, "slot でありうる最大。slot が分かれば同じ。手がかりが無ければ -1";
        holder: Entity, "重なっているか、付いているポケモン";
        hp: Number, "場のポケモンの、カードの最大 HP。効果による増減は含まない";
        damage: Number, "のっているダメージ（ダメカンの数の 10 倍）";
        entered_turn: Number, "場に出したか進化した番。準備で出したら 0";
        entered_this_turn: Flag, "今の番に場に出したか進化したか";
        poisoned: Flag, "どく";
        burned: Flag, "やけど";
        asleep: Flag, "ねむり";
        paralyzed: Flag, "マヒ";
        confused: Flag, "こんらん";
        poison_counters: Number, "どくにした効果が決めた、のせるダメカンの数。決めていなければ -1";
        burn_counters: Number, "やけどにした効果が決めた、のせるダメカンの数。決めていなければ -1";
        confusion_counters: Number, "こんらんにした効果が決めた、コインがウラのときにのせるダメカンの数。決めていなければ -1";
        sleep_coins: Number, "ねむりにした効果が決めた、回復を確かめるコインの数。決めていなければ -1";
        knocked_out: Flag, "効果できぜつさせられ、その効果の解決を待っているか";
        paralyzed_turn: Number, "マヒを受けた番。マヒでなければ 0";
        energy_grass: Number, "付いている草エネルギーの数";
        energy_fire: Number, "付いている炎エネルギーの数";
        energy_water: Number, "付いている水エネルギーの数";
        energy_lightning: Number, "付いている雷エネルギーの数";
        energy_psychic: Number, "付いている超エネルギーの数";
        energy_fighting: Number, "付いている闘エネルギーの数";
        energy_darkness: Number, "付いている悪エネルギーの数";
        energy_metal: Number, "付いている鋼エネルギーの数";
        energy_dragon: Number, "付いているドラゴンエネルギーの数";
        energy_fairy: Number, "付いているフェアリーエネルギーの数";
        energy_colorless: Number, "付いている無色エネルギーの数";
        energy_any: Number, "付いている、すべてのタイプとして働くエネルギーの数";
        energy_total: Number, "付いているエネルギーの数。2 つのタイプとして働くものは、両方のタイプの列に入るが、ここでは 1 度だけ数える";
        picked: Flag, "効果の中で 1 つずつ選んでいる途中の判断で、もう選んだか";
        held: Flag, "解決中の効果が、このあとのために持っているか（見たか、選び終えた）";
        face_up: Flag, "オモテになっているサイドか";
    }
}

row! {
    /// 場のポケモン 1 匹の、継続効果を反映した今の値と、この番に起きたこと。
    PokemonRow {
        known: Flag, "今の値があるか。準備の間は 0 で、下の値も 0";
        max_hp: Number, "最大 HP";
        retreat: Number, "にげるためのエネルギーの数";
        attack0_cost: Number, "1 つ目のワザに必要なエネルギーの数。効果で増えたり減ったりしたあとの数。0 ならエネルギーは要らない。ワザが無ければ -1";
        attack1_cost: Number, "2 つ目のワザ。attack0_cost と同じ";
        attack2_cost: Number, "3 つ目のワザ。attack0_cost と同じ";
        attack3_cost: Number, "4 つ目のワザ。attack0_cost と同じ";
        weakness_type: Category(v::ENERGY_TYPE), "弱点のタイプ";
        weakness_times: Number, "弱点の「×」の数";
        weakness_plus: Number, "弱点の「＋」の数";
        resistance_type: Category(v::ENERGY_TYPE), "抵抗力のタイプ";
        resistance_minus: Number, "抵抗力で減るダメージ";
        type_grass: Flag, "今、草タイプか";
        type_fire: Flag, "今、炎タイプか";
        type_water: Flag, "今、水タイプか";
        type_lightning: Flag, "今、雷タイプか";
        type_psychic: Flag, "今、超タイプか";
        type_fighting: Flag, "今、闘タイプか";
        type_darkness: Flag, "今、悪タイプか";
        type_metal: Flag, "今、鋼タイプか";
        type_dragon: Flag, "今、ドラゴンタイプか";
        type_fairy: Flag, "今、フェアリータイプか";
        type_colorless: Flag, "今、無色タイプか";
        abilities_active: Flag, "特性を持ち、それがなくなっていないか";
        tools_active: Flag, "付いているどうぐの効果が、なくなっていないか。どうぐが無くても 1";
        healed: Flag, "この番に、HP を回復したか";
        moved_from_bench: Flag, "この番に、ベンチからバトル場に出たか";
        moved_from_bench_last_turn: Flag, "1 つ前の番に、ベンチからバトル場に出たか";
        retreated: Flag, "持ち主の最後の番（今が持ち主の番なら今の番）に、バトル場からにげたか";
        tool_attached_from_hand: Flag, "この番に、手札からどうぐをつけたか";
        coins_reflipped: Flag, "この番に、ワザのコインを投げなおしたか";
        attack_damage_taken: Number, "最後の相手の番（今が相手の番なら今の番）に、相手のワザで受けたダメージ。回復しても減らない";
        damaged_in_active: Flag, "最後の相手の番に、バトル場で相手のワザのダメージを受けたか。今ベンチにいても 1";
    }
}

row! {
    /// 解決している途中のワザ、特性、トレーナーズ、どうぐの効果 1 つ。内側（次に進むもの）が先。
    ResolvingRow {
        source: Category(v::SOURCE), "効果を持つカードの種類";
        source_card: Card, "効果を持つカード";
        card: Entity, "そのカードが今どこにあるか分かれば、その行";
        attack: Number, "ワザなら、宣言したワザの、カードの中の並び順。ほかは -1";
        using_card: Card, "ワザなら、今解決しているワザが書かれているカード。効果で選んだワザを使っていれば、そのカード";
        using_attack: Number, "using_card の中の、今解決しているワザの並び順。ほかは -1";
        user: Category(v::SIDE), "使っているプレイヤー";
    }
}

row! {
    /// 場のポケモンかプレイヤーが受けている効果 1 つ。
    EffectRow {
        side: Category(v::SIDE), "効果を受けているプレイヤーか、ポケモンの持ち主";
        pokemon: Entity, "効果を受けているポケモン。プレイヤーが受けている効果なら -1";
        user: Category(v::SIDE), "効果を使ったプレイヤー。プレイヤーが受けている効果では 0。あとで出来事に合わせて働く効果なら、使ったプレイヤー";
        effect: Category(v::EFFECT), "効果の種類。`on:` は、出来事に合わせて働く効果";
        amount: Number, "増減する量、数、ワザの並び順";
        sets_amount: Flag, "amount だけ増減するのではなく、amount にするか";
        argument: Category(v::ARGUMENT), "効果の対象のタイプ、タグ、行動など。意味は効果の種類による";
        attack_card: Card, "ほかのカードに書かれているワザが使えないなら、そのカード。ほかは 0";
        when: Category(v::WHEN), "働く条件。0 はいつも";
        recipients: Category(v::RECIPIENTS), "効果を受けるもの";
        conditional: Flag, "場の様子による条件があるか";
        is_ability: Flag, "ポケモンが、場をはなれるまで特性として持つ効果か";
        period: Category(v::PERIOD), "働く期間の種類";
        while_user_active: Flag, "効果を使ったポケモンがバトル場をはなれたら消えるか";
        turns_left: Number, "最後に働く番まで、あと何番か。場にいるかぎりなら 0";
        source: Category(v::SOURCE), "効果を出したカードの種類";
        source_card: Card, "効果を出したカード";
        signature: Key, "効果の中身のハッシュ（31 ビット）。ほかの列が同じでも、中身が違えば違う";
    }
}

row! {
    /// 前の番と今の番のきぜつ、今の番に手札から出して使ったトレーナーズ、今の番に使った特性、最後に使った
    /// ワザのどれか 1 つ。
    HistoryRow {
        record: Category(v::HISTORY), "出来事の種類";
        side: Category(v::SIDE), "きぜつしたポケモンの持ち主か、使ったプレイヤーか、効果が働いたカードの持ち主";
        card: Card, "きぜつしたか、ワザか特性を使ったポケモンのいちばん上のカードか、使ったトレーナーズか、対戦中に 1 回の効果がもう働いたカード";
        turn: Number, "その番の数。対戦中に 1 回の効果では 0";
        pokemon: Entity, "ワザか特性を使ったポケモンが、まだ場にいれば、その行";
        index: Number, "ワザか特性の、カードの中の並び順。ほかは -1";
        attack_card: Card, "使ったワザが書かれているカード。ワザでなければ 0";
        by_gx_effect: Flag, "使ったワザの効果で、GX ワザを使ったか";
        by_attack_damage: Flag, "ワザのダメージできぜつしたか";
        type_grass: Flag, "きぜつしたとき、草タイプだったか";
        type_fire: Flag, "きぜつしたとき、炎タイプだったか";
        type_water: Flag, "きぜつしたとき、水タイプだったか";
        type_lightning: Flag, "きぜつしたとき、雷タイプだったか";
        type_psychic: Flag, "きぜつしたとき、超タイプだったか";
        type_fighting: Flag, "きぜつしたとき、闘タイプだったか";
        type_darkness: Flag, "きぜつしたとき、悪タイプだったか";
        type_metal: Flag, "きぜつしたとき、鋼タイプだったか";
        type_dragon: Flag, "きぜつしたとき、ドラゴンタイプだったか";
        type_fairy: Flag, "きぜつしたとき、フェアリータイプだったか";
        type_colorless: Flag, "きぜつしたとき、無色タイプだったか";
    }
}

row! {
    /// 選べる行動 1 つ。行の番号を `step` に渡す。
    ActionRow {
        action: Category(v::ACTION), "行動の種類";
        source: Entity, "選ぶ、使う、動かすカード。ワザとにげるは自分のバトルポケモン、AttackOf はワザが書かれているカード、BenchAttack はワザを使うベンチポケモン、スタジアムの効果は場のスタジアム、サイドを選ぶ行動は、見えていればそのサイド";
        target: Entity, "つける先か、進化させるポケモン。BenchAttack は、ほかのカードに書かれているワザなら、そのカード";
        source_card: Card, "source のカード";
        target_card: Card, "target のカード";
        number: Number, "数か並び順（枚数、サイドの位置、ワザ、特性、効果、答える HP）。無ければ -1";
        purpose: Category(v::PURPOSE), "行動ごとに使いみちが違う判断での、この行動の使いみち。きぜつしたポケモンの行き先を選ぶ TriggerOrder と、行き先の違うエネルギーがある RetreatEnergy で出し、ほかは 0";
    }
}

impl PokemonRow {
    pub(super) fn add_type(&mut self, energy_type: EnergyType) {
        *match energy_type {
            EnergyType::Grass => &mut self.type_grass,
            EnergyType::Fire => &mut self.type_fire,
            EnergyType::Water => &mut self.type_water,
            EnergyType::Lightning => &mut self.type_lightning,
            EnergyType::Psychic => &mut self.type_psychic,
            EnergyType::Fighting => &mut self.type_fighting,
            EnergyType::Darkness => &mut self.type_darkness,
            EnergyType::Metal => &mut self.type_metal,
            EnergyType::Dragon => &mut self.type_dragon,
            EnergyType::Fairy => &mut self.type_fairy,
            EnergyType::Colorless => &mut self.type_colorless,
        } = 1;
    }
}

impl HistoryRow {
    pub(super) fn add_type(&mut self, energy_type: EnergyType) {
        *match energy_type {
            EnergyType::Grass => &mut self.type_grass,
            EnergyType::Fire => &mut self.type_fire,
            EnergyType::Water => &mut self.type_water,
            EnergyType::Lightning => &mut self.type_lightning,
            EnergyType::Psychic => &mut self.type_psychic,
            EnergyType::Fighting => &mut self.type_fighting,
            EnergyType::Darkness => &mut self.type_darkness,
            EnergyType::Metal => &mut self.type_metal,
            EnergyType::Dragon => &mut self.type_dragon,
            EnergyType::Fairy => &mut self.type_fairy,
            EnergyType::Colorless => &mut self.type_colorless,
        } = 1;
    }
}

impl EntityRow {
    /// 1 枚が 1 個ぶんでないエネルギーもあるので、数は `units` 個ぶん。
    pub(super) fn add_energy(&mut self, provides: Provides, units: u8) {
        let units = i32::from(units);
        let add = |count: &mut i32| *count = count.saturating_add(units);
        add(&mut self.energy_total);
        match provides {
            Provides::AllTypes => add(&mut self.energy_any),
            Provides::Type(energy_type) => add(self.energy_of(energy_type)),
            Provides::TwoTypes(a, b) => {
                add(self.energy_of(a));
                add(self.energy_of(b));
            }
            Provides::OfAnyType(types) => {
                for energy_type in types.into_iter().flatten() {
                    add(self.energy_of(energy_type));
                }
            }
        }
    }

    fn energy_of(&mut self, energy_type: EnergyType) -> &mut i32 {
        match energy_type {
            EnergyType::Grass => &mut self.energy_grass,
            EnergyType::Fire => &mut self.energy_fire,
            EnergyType::Water => &mut self.energy_water,
            EnergyType::Lightning => &mut self.energy_lightning,
            EnergyType::Psychic => &mut self.energy_psychic,
            EnergyType::Fighting => &mut self.energy_fighting,
            EnergyType::Darkness => &mut self.energy_darkness,
            EnergyType::Metal => &mut self.energy_metal,
            EnergyType::Dragon => &mut self.energy_dragon,
            EnergyType::Fairy => &mut self.energy_fairy,
            EnergyType::Colorless => &mut self.energy_colorless,
        }
    }
}

use sonettobuf::CardInfo;

use super::SovereignChargeTarget;

#[derive(Debug, Clone, PartialEq)]
pub enum CardChange {
    ConvertRefilled {
        index: usize,
        card: CardInfo,
        team_type: i32,
    },
    SovereignCharged {
        card: CardInfo,
        target: SovereignChargeTarget,
        team_type: i32,
    },
    SovereignUnlocked {
        card: CardInfo,
        team_type: i32,
    },
    HedoneUnlocked {
        card: CardInfo,
        index: usize,
        team_type: i32,
    },
    InsertHand {
        target_uid: i64,
        card: CardInfo,
        index: usize,
        team_type: i32,
    },
    DeckCount {
        deck_num: i32,
        team_type: i32,
    },
    DeckGenerated {
        cards: Vec<CardInfo>,
        team_type: i32,
    },
    CardsPush {
        cards: Vec<CardInfo>,
        team_type: i32,
    },
    /// The queued cards with their 强梁既出 zones (ToCardAreaRedOrBlue).
    QueuedAreas {
        cards: Vec<CardInfo>,
    },
    AddHand {
        target_uid: i64,
        card: CardInfo,
    },
    PrecastPrinted {
        card: CardInfo,
    },
    TuningRemove {
        index: usize,
        team_type: i32,
    },
    /// A tuning skill that discards one 交感能量 card and draws another
    /// (30010701): written as a removal and an added card naming the skill.
    EnergySwap {
        index: usize,
        skill_id: i32,
        card: CardInfo,
        team_type: i32,
    },
    TuningPrecast {
        card: CardInfo,
        team_type: i32,
    },
    OwnedAddHand {
        card: CardInfo,
        team_type: i32,
    },
    HedoneAdd {
        card: CardInfo,
        index: usize,
        team_type: i32,
    },
    SpCardAdd {
        target_uid: i64,
        skill_id: i32,
        reserve_id: i64,
        team_type: i32,
    },
    /// A 预备 card made by the player's side rather than a hero (30010702).
    SidePrecast {
        card: CardInfo,
        skill_id: i32,
        cast_skill_id: i32,
        team_type: i32,
    },
    ChangeToTemp {
        target_uid: i64,
        reserve_str: String,
        team_type: i32,
    },
    Enchant {
        cards: Vec<CardInfo>,
        indices: Vec<usize>,
        team_type: i32,
    },
    MarkTemporary {
        indices: Vec<usize>,
        team_type: i32,
        config_effect: i32,
    },
    CardsCompose {
        cards: Vec<CardInfo>,
        team_type: i32,
    },
}

use std::sync::Arc;

use sonettobuf::{CardInfo, FightEntityInfo};

use crate::engine::skill::rule::{DefinitionKey, RuleDomain};
use crate::engine::{event::payload::BattleEvent, skill::rule::CommandOrigin};

use super::{
    CardChange, CardManager, CardPlayChoice, CardPrepareAiSkill, EnchantedType, PlayedCard,
    PreparedAiSkill, QueuedAssistAction, SovereignEnhancement,
};

mod execute;

pub(super) use execute::execute;

pub const CARD_PLAY_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "CardPlay"),
};

pub const CARD_ENERGY_CLEAR_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "PlayerActionsResolvedCardEnergy"),
};

#[derive(Debug, Clone, PartialEq)]
pub struct CardSetup {
    pub hand: Vec<CardInfo>,
    pub draw_pile: Vec<CardInfo>,
    pub deck_num: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporaryCardKind {
    GenericSkill,
    ConfiguredSkill,
    PrecastSkill,
    ConfiguredSkill3,
    RoundStartSkill3,
    HeroSkill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardAddTemporary {
    pub origin: CommandOrigin,
    pub target_uid: i64,
    pub skill_id: i32,
    pub hero_id: Option<i32>,
    pub reserve_id: i64,
    pub team_type: i32,
    pub kind: TemporaryCardKind,
    /// The skill whose behavior made the card, when one did (0 otherwise).
    pub cast_skill_id: i32,
}

/// Cards a skill puts into the player's deck (60096 CardDeckGenerate), such as
/// the 【空弹壳】 8-19's enemy shuffles in. They raise the deck count, are drawn
/// like any deck card, and leave the deck for good once drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct CardGenerateDeck {
    pub origin: CommandOrigin,
    pub cards: Vec<CardInfo>,
    pub team_type: i32,
}

/// A card no entity owns (uid 0, hero 0), such as 12-22's 「最后的术式」 from a battle selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardAddFieldCard {
    pub origin: CommandOrigin,
    pub skill_id: i32,
    pub team_type: i32,
}

/// 60006 AddSpCard: a side's special card (11-5 野菊花's 「寻找掩护」 530000435). On the
/// player's side it joins the hand as a permanent unowned card (uid 0, hero 0); the enemy side's
/// copy only shows as its SPCARDADD (official 2026-12-15 capture: the player's hand grew by one
/// card a round while both sides' rules fired).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardAddSpCard {
    pub origin: CommandOrigin,
    /// The side (or entity) the card is announced on: the effect's target.
    pub target_uid: i64,
    pub skill_id: i32,
    pub team_type: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardAddGenerated {
    pub origin: CommandOrigin,
    pub target_uid: i64,
    pub skill_id: i32,
    pub hero_id: Option<i32>,
    pub team_type: i32,
    /// The card composes like a skill group although it is in none: its next
    /// rank is the next skill id with the next skillRank (冷周六's 嘶嘶！
    /// 31160101 → 31160102 → 31160103).
    pub rank_chain: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardAddHedone {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub skill_id: i32,
    pub hero_id: i32,
    pub team_type: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardInsertSovereign {
    pub origin: CommandOrigin,
    pub target_uid: i64,
    pub skill_id: i32,
    pub hero_id: i32,
    pub max_position: usize,
    pub team_type: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardInitialSovereignBoost {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub index: usize,
    pub distance: usize,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SovereignBoostChange {
    pub from_index: usize,
    pub to_index: usize,
    pub card: CardInfo,
    pub team_type: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardAddUniversal {
    pub origin: CommandOrigin,
    pub count: i32,
    pub rank: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardRedealKeepRanks {
    pub origin: CommandOrigin,
    pub replacements: Vec<CardInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardUseUniversal {
    pub origin: CommandOrigin,
    pub universal_index: usize,
    pub target_index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardAddCrystal {
    pub origin: CommandOrigin,
    pub card: CardInfo,
    pub rank_group: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardAddPrecast {
    pub origin: CommandOrigin,
    pub card: CardInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardAddMissingPrecast {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub hero_id: i32,
    pub skill_group: [i32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardEnergyChange {
    pub origin: CommandOrigin,
    pub delta: i32,
    pub count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardHandLimitChange {
    pub origin: CommandOrigin,
    pub target_uid: i64,
    pub delta: i32,
    pub resulting_limit: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardEnchantHand {
    pub origin: CommandOrigin,
    pub indices: Vec<usize>,
    pub enchant: EnchantedType,
    pub duration: i32,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardMarkTemporary {
    pub origin: CommandOrigin,
    pub indices: Vec<usize>,
    pub team_type: i32,
    pub config_effect: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardPersistTemporary {
    pub origin: CommandOrigin,
    pub indices: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardEnergyAllocation {
    pub origin: CommandOrigin,
    pub energies: Vec<i32>,
    pub limit: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardChangeToTemporary {
    pub origin: CommandOrigin,
    pub index: usize,
    pub skill_id: i32,
    pub target_uid: i64,
    pub reserve: String,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardPlay {
    pub origin: CommandOrigin,
    pub hand_index: usize,
    pub target_uid: Option<i64>,
    pub chosen_skill_id: Option<i32>,
    pub choice: Option<Box<CardPlayChoice>>,
    pub recorded_skill: Option<crate::engine::skill::action::SkillRequest>,
}

impl CardPlay {
    pub(crate) fn check_choice(
        card: &CardInfo,
        chosen: Option<i32>,
        catalog: crate::catalog::BattleCatalog,
    ) -> Result<(), CardCommandError> {
        let Some(chosen) = chosen else {
            return Ok(());
        };
        let allowed = card.skill_id.is_some_and(|skill_id| {
            skill_id == chosen
                || crate::catalog::configured_card_choices(catalog.game_data(), skill_id)
                    .any(|choice| choice == chosen)
        });
        if allowed {
            Ok(())
        } else {
            Err(CardCommandError::InvalidPlaySkill)
        }
    }

    pub(crate) fn planned_skill(&self, visible: Option<&CardInfo>) -> Option<(i64, i32)> {
        let source = self
            .choice
            .as_ref()
            .map(|choice| &choice.source)
            .or(visible)?;
        let skill_id = self.choice.as_ref().map_or_else(
            || self.chosen_skill_id.or(source.skill_id),
            |choice| choice.played.skill_id,
        )?;
        (skill_id > 0).then_some((source.uid.unwrap_or_default(), skill_id))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardDraw {
    pub origin: CommandOrigin,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardOpeningDraw {
    pub origin: CommandOrigin,
    pub cards: Vec<CardInfo>,
    pub normal_deck_draws: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardConvertRefilled {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub index: usize,
    pub card: CardInfo,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardRefillOne {
    pub origin: CommandOrigin,
    pub card: CardInfo,
    pub stage: CardRefillStage,
    pub consume_draw_pile: bool,
    pub consume_deck: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardRefillStage {
    Opening,
    AfterActions,
    RoundStart,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardSetUltimateAvailability {
    pub origin: CommandOrigin,
    pub card: CardInfo,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardRefreshAiQueue {
    pub origin: CommandOrigin,
    pub cards: Vec<CardInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardSetTeamCards {
    pub origin: CommandOrigin,
    pub cards: Vec<CardInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardSetAiQueue {
    pub origin: CommandOrigin,
    pub cards: Vec<CardInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardRecordAiCast {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardRemoveOwner {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardReplaceOwnerSkills {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub base_group1: Vec<i32>,
    pub base_group2: Vec<i32>,
    pub replacement_group1: Vec<i32>,
    pub replacement_group2: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardOwnerRemoval {
    pub owner_uid: i64,
    pub team_type: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardInvalidateAiOwner {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardInvalidatedAi {
    pub card_index: i32,
    pub team_type: i32,
    pub config_effect: i32,
    pub card: CardInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardInvalidatePlayed {
    pub origin: CommandOrigin,
    pub card_index: i32,
    pub restore: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardRankChange {
    pub owner_uid: i64,
    pub card_index: i32,
    pub card: CardInfo,
    pub rewritten: bool,
    pub rank_delta: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardRankFailure {
    pub owner_uid: i64,
    pub card_index: i32,
    pub card: Box<CardInfo>,
    pub requested_delta: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CardRankResult {
    Changed(Box<CardRankChange>),
    Failed(CardRankFailure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueuedCardRankUp {
    pub card_index: i32,
    pub levels: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueuedCardRankChange {
    pub card_index: i32,
    pub levels: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandCardRankUp {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub hand_index: usize,
    pub target_rank: Option<i32>,
}

/// One of the owner's hand cards drops `levels` ranks, stopping at rank 1 (50009 `1#0#-N`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandCardRankDown {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub hand_index: usize,
    pub levels: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardDeckRankUpRange {
    pub origin: CommandOrigin,
    pub from: usize,
    pub to: usize,
    pub rank_delta: i32,
    pub(crate) draw_order: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardQueueUse {
    pub origin: CommandOrigin,
    pub card_index: i32,
    pub card: CardInfo,
    pub team_type: i32,
    pub source_skill_id: i32,
    pub reserve_id: i32,
    pub action: Option<crate::engine::skill::action::SkillInvocation>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueuedUseCard {
    pub card_index: i32,
    pub card: CardInfo,
    pub team_type: i32,
    pub source_skill_id: i32,
    pub reserve_id: i32,
    pub action: Option<crate::engine::skill::action::SkillInvocation>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardRecordCastChannel {
    pub origin: CommandOrigin,
    pub buff_uid: i64,
    pub cards: Vec<CardInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardConsumeForEffect {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub indices: Vec<usize>,
    pub kind: CardConsumptionKind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CardConsumptionKind {
    #[default]
    Generic,
    PaperCircle,
    Hedone,
    /// Trapped cards blown up by 60099, whoever owns them (8-18 精准牵制).
    Trap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardUnlockHedone {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub skill_id: i32,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CardCommand {
    Setup(CardSetup),
    PreserveRefillFloor,
    PreserveDeckCount,
    ConsumeForEffect(CardConsumeForEffect),
    Move {
        origin: CommandOrigin,
        from_index: usize,
        to_index: usize,
    },
    UseUniversal(CardUseUniversal),
    Dissolve {
        origin: CommandOrigin,
        card_index: usize,
    },
    AddGenerated(CardAddGenerated),
    AddFieldCard(CardAddFieldCard),
    AddSpCard(CardAddSpCard),
    GenerateDeck(CardGenerateDeck),
    AddHedone(CardAddHedone),
    InsertSovereign(CardInsertSovereign),
    InitialSovereignBoost(CardInitialSovereignBoost),
    ShiftSovereign {
        origin: CommandOrigin,
        owner_uid: i64,
        distance: usize,
        team_type: i32,
    },
    UnlockSovereign {
        origin: CommandOrigin,
        owner_uid: i64,
        team_type: i32,
    },
    UnlockHedone(CardUnlockHedone),
    ChargeSovereign {
        origin: CommandOrigin,
        owner_uid: i64,
        kind: SovereignEnhancement,
        after_card_index: i32,
        team_type: i32,
    },
    AddUniversal(CardAddUniversal),
    RemoveByTuning {
        origin: CommandOrigin,
        index: usize,
        team_type: i32,
    },
    /// Discards the 交感能量 card at `index` and draws one card in its stead;
    /// the executor picks `draw` from the draw pile through the round's draws.
    SwapEnergy {
        origin: CommandOrigin,
        index: usize,
        skill_id: i32,
        team_type: i32,
        draw: Option<CardInfo>,
    },
    RedealKeepRanks {
        origin: CommandOrigin,
    },
    ApplyRedealKeepRanks(CardRedealKeepRanks),
    AddTemporary(CardAddTemporary),
    AddCrystal(CardAddCrystal),
    AddPrecast(CardAddPrecast),
    AddTuningPrecast {
        origin: CommandOrigin,
        card: CardInfo,
        team_type: i32,
    },
    AddSelectedPrecast(CardAddPrecast),
    AddMissingPrecast(CardAddMissingPrecast),
    ChangeToTemporary(CardChangeToTemporary),
    EnchantHand(CardEnchantHand),
    MarkTemporary(CardMarkTemporary),
    PersistTemporary(CardPersistTemporary),
    ExpireTemporary {
        origin: CommandOrigin,
    },
    Play(CardPlay),
    Draw(CardDraw),
    DealOpening(CardOpeningDraw),
    RecycleDrawPile {
        origin: CommandOrigin,
        team_type: i32,
    },
    RefillOne(CardRefillOne),
    ConvertRefilled(CardConvertRefilled),
    SetUltimateAvailability(CardSetUltimateAvailability),
    RefreshAiQueue(CardRefreshAiQueue),
    PrepareAiSkill(CardPrepareAiSkill),
    SetAiQueue(CardSetAiQueue),
    RecordAiCast(CardRecordAiCast),
    SetTeamCards(CardSetTeamCards),
    RemoveOwner(CardRemoveOwner),
    /// Removes a fallen hero's cards and leaves the gap for the hand settlement
    /// queued right after it, which composes and pays the composition moxie in
    /// the step where the hero fell, as officially.
    RemoveFallenOwner(CardRemoveOwner),
    RemoveDefeatedAiOwner {
        owner: CardRemoveOwner,
        defeated: Arc<[i64]>,
    },
    InvalidateAiOwner(CardInvalidateAiOwner),
    ReplaceOwnerSkills(CardReplaceOwnerSkills),
    ReplaceUpgradeSkills(CardReplaceOwnerSkills),
    InvalidatePlayed(CardInvalidatePlayed),
    ComposeAdjacent {
        origin: CommandOrigin,
    },
    /// Composes adjacent cards except those of the fallen owners.
    ComposeAdjacentAmongLiving {
        origin: CommandOrigin,
        fallen: Vec<i64>,
    },
    ComposeOpeningPair {
        origin: CommandOrigin,
    },
    AllocateEnergy(CardEnergyAllocation),
    ChangeBasicEnergy(CardEnergyChange),
    ClearEnergy {
        origin: CommandOrigin,
    },
    ChangeHandLimit(CardHandLimitChange),
    SetTuningHandLimit(CardHandLimitChange),
    ClearHandLimit {
        origin: CommandOrigin,
        dealt_slots: usize,
    },
    RankUpQueued {
        origin: CommandOrigin,
        after_card_index: i32,
        count: i32,
        levels: i32,
    },
    RewriteQueuedRanks {
        origin: CommandOrigin,
        upgrades: Vec<QueuedCardRankUp>,
    },
    ChangeQueuedRanks {
        origin: CommandOrigin,
        changes: Vec<QueuedCardRankChange>,
    },
    RankUpHand(HandCardRankUp),
    RankDownHand(HandCardRankDown),
    RankUpDeckRange(CardDeckRankUpRange),
    CompleteActionPhase {
        origin: CommandOrigin,
        carried_cards: Vec<(i64, i32)>,
    },
    BeginPostActionRefill {
        origin: CommandOrigin,
    },
    ResolvePlayedRanks {
        origin: CommandOrigin,
    },
    RecordCastChannel(CardRecordCastChannel),
    ResolveCastChannel {
        origin: CommandOrigin,
        buff_uid: i64,
    },
    RemoveCastChannel {
        origin: CommandOrigin,
        buff_uid: i64,
    },
    QueueUseCard(Box<CardQueueUse>),
    QueueAssistAction {
        origin: CommandOrigin,
        card: CardInfo,
    },
    /// 强梁既出 announcing the queued cards with their zones (ToCardAreaRedOrBlue 304).
    ReportQueuedAreas {
        origin: CommandOrigin,
    },
}

impl CardCommand {
    pub const fn remove_owner(command: CardRemoveOwner) -> Self {
        Self::RemoveOwner(command)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardChangeKind {
    QueuedAreasReported,
    SpCardAdded,
    SovereignCharged,
    SovereignUnlocked,
    HedoneUnlocked,
    InitialSovereignBoost,
    SovereignShifted,
    SovereignInserted,
    Setup,
    ConsumedForEffect,
    Moved,
    Dissolved,
    GeneratedAdded,
    OwnedGeneratedAdded,
    HedoneAdded,
    UniversalAdded,
    TuningRemoved,
    EnergySwapped,
    TuningPrecastAdded,
    RedealtKeepRanks,
    GenericTemporaryAdded,
    TemporaryAdded,
    /// A 预备 card the player's side (not a hero) creates, such as 30010702's
    /// 混沌交感能量Ⅱ: written as Addsphandcard carrying the card.
    SidePrecastAdded,
    ConfiguredSkill3Added,
    HeroTemporaryAdded,
    CrystalAdded,
    PrecastAdded,
    TemporaryChanged,
    Enchanted,
    TemporaryPersisted,
    TemporaryExpired,
    Played,
    Drawn,
    OpeningDrawn,
    DrawPileRecycled,
    DeckGenerated,
    Refilled,
    RefilledConverted,
    UltimateAvailabilityChanged,
    AiQueueRefreshed,
    AiSkillPrepared,
    AiQueueSet,
    AiCastRecorded,
    TeamCardsSet,
    AiOwnerRemoved,
    AiCardsInvalidated,
    OwnerSkillsReplaced,
    UpgradeSkillsReplaced,
    PlayedInvalidated,
    Composed,
    EnergyAllocated,
    EnergyChanged,
    EnergyCleared,
    HandLimitChanged,
    HandLimitCleared,
    QueuedRanksChanged,
    HandRankChanged,
    DeckTopRanksChanged,
    ActionPhaseCompleted,
    PostActionRefillStarted,
    PlayedRanksResolved,
    CastChannelRecorded,
    CastChannelResolved,
    CastChannelRemoved,
    UseCardQueued,
    AssistActionQueued,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardChanges {
    pub origin: Option<CommandOrigin>,
    pub kind: CardChangeKind,
    pub before: Vec<CardInfo>,
    pub after: Vec<CardInfo>,
    pub added: Option<CardInfo>,
    pub played: Option<PlayedCard>,
    pub drawn: Vec<CardInfo>,
    pub composed_owners: Vec<i64>,
    pub operation: Option<CardChange>,
    pub queued_use_card: Option<QueuedUseCard>,
    pub assist_action: Option<QueuedAssistAction>,
    pub rank_results: Vec<CardRankResult>,
    pub consumed_indices: Vec<usize>,
    pub expired_indices: Vec<usize>,
    pub consumed_owner_uid: Option<i64>,
    pub consumption_kind: Option<CardConsumptionKind>,
    pub entity: Option<FightEntityInfo>,
    pub hand_limit: Option<(i64, i32)>,
    pub owner_removal: Option<CardOwnerRemoval>,
    pub sovereign_boost: Option<SovereignBoostChange>,
    pub ai_invalidations: Vec<CardInvalidatedAi>,
    pub ai_queue: Option<Vec<CardInfo>>,
    pub team_cards: Option<Vec<CardInfo>>,
}

impl CardChanges {
    pub fn events(&self) -> Vec<BattleEvent> {
        let mut events: Vec<_> = self
            .origin
            .filter(|_| self.before != self.after)
            .map(|origin| {
                BattleEvent::CardChanged(crate::engine::event::payload::CardChangeEvent {
                    origin,
                    kind: self.kind,
                    before_count: self.before.len() as i32,
                    after_count: self.after.len() as i32,
                    before_energy: total_energy(&self.before),
                    after_energy: total_energy(&self.after),
                })
            })
            .into_iter()
            .collect();
        if let (
            Some(origin),
            Some(CardChange::InsertHand {
                target_uid,
                index,
                team_type,
                ..
            }),
        ) = (self.origin, &self.operation)
        {
            events.push(BattleEvent::SovereignCardCreated(
                crate::engine::event::payload::SovereignCardCreatedEvent {
                    origin,
                    owner_uid: *target_uid,
                    index: *index,
                    team_type: *team_type,
                },
            ));
        }
        events
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardCommandError {
    PlayForbidden,
    InvalidCommand,
    InvalidPlaySkill,
    InvalidPlayIndex,
    PlayedCardNotFound,
}

fn total_energy(cards: &[CardInfo]) -> i32 {
    cards
        .iter()
        .map(|card| card.energy.unwrap_or_default())
        .fold(0_i32, i32::saturating_add)
}

#[cfg(test)]
mod tests;

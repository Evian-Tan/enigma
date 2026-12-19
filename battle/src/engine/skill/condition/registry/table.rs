use super::*;
use crate::engine::skill::behavior::registry::{
    ADD_BUFF_KEY, ADD_DEVICE_POWER_KEY, SET_DEVICE_SKILL_INDEX_KEY,
};

condition_definitions! {
    [789208] "Rank" => rank::minimum, predicate(&[]);
    [789105] "Rank" => rank::minimum, setup_route(SetupStage::AfterRoundStart, 0, &[]);
    [789210] "Rank" => rank::minimum, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [10500] "None" => sovereign_card::created, in_independent_frame(reaction_targets_owner(event_trigger(EventKind::SovereignCardCreated, None)));
    [0] "None" => none::always, predicate(&[]);
    [5 as ENTER_FIGHT_KEY] "EnterFight" => lifecycle::enter_fight, reactivates_on(in_event_sibling_frame(setup_route(SetupStage::EnterFight, 0, &[])), &[EventKind::EntityEntered, EventKind::EntityTransformed]);
    [55] "None" => none::enter_battle, with_defender_companion_setup(companion_setup(event_trigger(EventKind::EntityEntered, None), &[(SetupStage::EnterBattleStatic, 0)]), SetupStage::DefenderEntryActivation, 0);
    [1050, 655036, 655038] "None" => none::enter_battle, companion_setup(event_trigger(EventKind::EntityEntered, None), &[(SetupStage::EnterBattleStatic, 0)]);
    [6] "None" => none::unconditional, setup_route(SetupStage::Unconditional, 0, &[]);
    [5021 as BATTLE_START_KEY] "EnterFight" => lifecycle::battle_start, reactivates_on(setup_route(SetupStage::BattleStart, 0, &[]), &[EventKind::ReserveEntry, EventKind::WaveEntry]);
    // 6-24 对位阵列 20007/20008: the boss circle's enemySkills 11730041/11730051 run for every
    // player unit at the player round start, ahead of their own round-start passives (official capture).
    [100 as ROUND_START_KEY] "None" => none::round_start, opposing_array_setup(setup_route(SetupStage::RoundStart, -1, &[]));
    [101] "None" => none::round_start, opposing_array_setup(setup_route(SetupStage::RoundStartCondition, 101, &[]));
    [102 as ROUND_START_CONDITION_KEY] "None" => none::round_start, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [103] "None" => none::round_start, setup_route(SetupStage::RoundStart, 1, &[]);
    [104] "None" => none::round_start, defender_setup_after_power_clear(opposing_array_setup(setup_route(SetupStage::RoundStartLate, 0, &[])));
    [45100 as ROUND_INTERVAL_KEY] "HeroRoundInterval" => lifecycle::period_then_start, setup_route(SetupStage::RoundStart, -1, &[]);
    [45101] "HeroRoundInterval" => lifecycle::round_start_interval, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [727100] "RoundAfter" => lifecycle::after_round, opening_owner_both_sides(setup_route(SetupStage::RoundStartCondition, 100, &[]));
    // `period#start` like 45104: 30030145 `45102#2#1` is 「奇数回合开始时」, 1289001 `45102#1#6`
    // 「5回合后，每回合开始」, 12-21 厄险 104332141 `45102#2#3` 「第3回合开始时」 (official 2106);
    // a bare `45102#1` (817000202 「回合开始时」) is every round.
    [45102 as ROUND_TRANSITION_INTERVAL_KEY] "HeroRoundInterval" => lifecycle::period_then_optional_start, setup_route(SetupStage::RoundTransitionStart, 0, &[]);
    [45104] "HeroRoundInterval" => lifecycle::period_then_start, setup_route(SetupStage::RoundTransitionStart, 1, &[]);
    [48001, 48002, 48003, 48004, 48005] "None" => lifecycle::sonnet_rule_round, setup_route(SetupStage::RoundTransitionStart, 0, &[]);
    [45105] "HeroRoundInterval" => lifecycle::period_then_start, setup_route(SetupStage::AfterRoundStart, 0, &[]);
    [45106] "HeroRoundInterval" => lifecycle::period_then_start, setup_route(SetupStage::CardSetup, 0, &[]);
    // 45301 is the SmallRoundEnd sibling of 45302 (301 = small round end): 3-15's machines cast
    // 2233/2234 (`45301#3#1`) before SMALLROUNDEND, every 3 rounds of their own (official 1003, 1124).
    [45301] "HeroRoundInterval" => lifecycle::owner_period_then_start, event_trigger(EventKind::SmallRoundEnd, None);
    [45302] "HeroRoundInterval" => lifecycle::period_then_start, event_trigger(EventKind::RoundEnd, None);
    [45303] "HeroRoundInterval" => lifecycle::round_start_interval, reaction_targets_owner(event_trigger(EventKind::RoundEndEntitySettlement, None));
    // 1-16 2312 "45304#2#2": official 2226 petrifies at the ends of rounds 2/4/6, in the owner's
    // round end after its actions (the same lane as 57304 beside it and 42304).
    [45304] "HeroRoundInterval" => lifecycle::period_then_optional_start, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [10411] "None" => none::round_start, setup_route(SetupStage::RoundStart, 3, &[]);
    [105] "None" => none::after_round_start, setup_route(SetupStage::AfterRoundStart, 0, &[]);
    [106] "None" => none::card_setup, setup_route(SetupStage::CardSetup, 0, &[]);
    [742106] "PerBloodPoolAddOrDec" => bloodtithe_progress::parse, bloodtithe_gain(companion_setup(event_trigger(EventKind::RoundStartCard, None), &[(SetupStage::CardSetup, 0)]));
    [742209] "PerBloodPoolAddOrDec" => bloodtithe_progress::parse, bloodtithe_gain(after_settlement(event_target_observes(event_trigger(EventKind::TargetAttacked, None))));
    [742210] "PerBloodPoolAddOrDec" => bloodtithe_progress::parse, bloodtithe_gain(reaction_targets_causing_frame(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit))));
    [552106] "Random" => parse::random, setup_route(SetupStage::CardSetup, 0, &[]);
    [107] "None" => none::before_ap_resolve, companion_setup(event_trigger(EventKind::ActionQueueCommitted, None), &[(SetupStage::GeneratedCard, 0)]);
    [203 as SKILL_ACTION_START_KEY] "None" => none::skill_action_start, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [201 as SOURCE_OPENING_KEY] "None" => none::skill_action_start, event_trigger(EventKind::SkillAction, Some(SkillPhase::SourceOpening));
    [205] "None" => none::skill_action_start, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [208 as AFTER_DAMAGE_KEY] "None" => none::skill_action_after_damage, reaction_targets_delegated_anchor(actions_only(uses_hit_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)))));
    [210 as AFTER_HIT_KEY] "None" => none::skill_action_after_hit, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [202, 206, 207, 2011, 2082, 900, 901, 905, 908, 910, 930, 1041] "None" => none::skill_action, event_trigger(EventKind::SkillAction, None);
    [204] "None" => none::skill_action, incoming_attack_modifier(event_trigger(EventKind::SkillAction, None));
    [903] "None" => none::emitter_skill_action, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [2092] "None" => trigger::parse_guard_broken, reaction_targets_event_source(event_trigger(EventKind::ToughnessBroken, None));
    [783101] "IsBroken" => trigger::parse_entity_broken, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    // 14-21 phase-2 摩根's 硫磺屏障 119401151 `783301!`: while its toughness stands, it casts
    // 燎原哀歌 119401157 at round end (capture 2246: every round from R8, under 119401151).
    [783301] "IsBroken" => trigger::parse_entity_broken, event_trigger(EventKind::SmallRoundEnd, None);
    [783102] "IsBroken" => trigger::parse_entity_broken, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [1061] "None" => none::action_queue_committed, in_independent_frame(event_trigger(EventKind::ActionQueueCommitted, None));
    [2081] "None" => none::skill_cast, uses_active_skill_targets(event_trigger(EventKind::SkillCast, None));
    [209, 211] "None" => none::attacked, attacked_skills(event_target_observes(event_trigger(EventKind::TargetAttacked, None)));
    [212] "None" => none::ally_action, reaction_targets_causing_frame(event_trigger(EventKind::AllyAction, None));
    [52008 as EX_POINT_CHANGED_KEY] "None" => none::unconditional_without_arguments, reaction_targets_owner(before_publish(event_trigger(EventKind::ExPointChanged, None)));
    [214] "None" => none::shell_deploy, reaction_targets_causing_frame(event_trigger(EventKind::ShellDeployed, None));
    [215] "None" => none::shell_retrieve, reaction_targets_causing_frame(event_trigger(EventKind::ShellRetrieved, None));
    [501000] "None" => none::qte_round_enter, event_trigger(EventKind::QteRoundEnter, None);
    [502000] "None" => none::qte_round_exit, event_trigger(EventKind::QteRoundExit, None);
    [301] "None" => none::small_round_end, event_trigger(EventKind::SmallRoundEnd, None);
    [302 as ROUND_END_KEY] "None" => none::round_end, reaction_targets_owner(event_trigger(EventKind::RoundEnd, None));
    [305] "None" => none::round_end_after_settlement, group_reaction_v7(BehaviorKind::Summon, in_independent_frame(event_trigger(EventKind::RoundEndAfterOwnerSettlement, None)));
    [306] "None" => none::round_end, event_trigger(EventKind::RoundEnd, None);
    [98306] "IndicatorNum" => indicator::at_least, event_trigger(EventKind::RoundEnd, None);
    [303] "None" => none::round_end_entity_settlement, reaction_targets_owner(event_trigger(EventKind::RoundEndEntitySettlement, None));
    [307] "None" => none::round_end_final_settlement, event_trigger(EventKind::RoundEndFinalSettlement, None);
    [304] "None" => none::round_end_after_settlement, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [402 as AFTER_ATTACK_KEY] "None" => none::skill_after_attack, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [552402] "Random" => parse::random, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    // 10-22's 110160143 (颂祷: a normal spell repeats at 50%, "502208#2&19#110160101&552208#500"),
    // official 1040 000221: two of the minions' attacks under 颂祷 repeated.
    [552208] "Random" => parse::random, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [620402] "CurrSkillLevel" => active_skill::rank, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [931] "None" => none::impromptu_resolved, event_trigger(EventKind::ImpromptuResolved, None);
    [19] "HasBuffId" => buff::buff_present, filters_behavior_targets(predicate(&[]));
    [19002] "HasBuffId" => buff::buff_present, companion_setup(filters_behavior_targets(predicate(&[])), &[(SetupStage::EnterFight, 0)]);
    [19003] "HasBuffId" => buff::buff_present, filters_behavior_targets(predicate(&[EventKind::BuffAdded, EventKind::BuffChanged]));
    [19004] "HasBuffId" => buff::direct_buff_present, filters_behavior_targets(predicate(&[EventKind::BuffAdded, EventKind::BuffChanged]));
    [19012] "HasBuffId" => buff::buff_present, filters_behavior_targets(predicate(&[]));
    [19100] "HasBuffId" => buff::buff_present, opening_buff_maintenance(filters_behavior_targets(setup_route(SetupStage::RoundStartCondition, 100, &[])));
    [19101] "HasBuffId" => buff::buff_present, filters_behavior_targets(setup_route(SetupStage::RoundStartCondition, 101, &[]));
    [19102] "HasBuffId" => buff::buff_present, filters_behavior_targets(setup_route(SetupStage::RoundStartCondition, 102, &[]));
    [56102] "NoBuff" => buff::status_or_buff_absent, filters_behavior_targets(setup_route(SetupStage::RoundStartCondition, 102, &[]));
    // 14-12 / 14-13 空铠甲's 入侵者止步 119401131 `18101#7`: at its round start, while shielded,
    // it casts 「本职工作。」 at a random enemy (captures 2223 / 2231: every round from R2).
    [18101] "HasBuff" => buff::primary_status_present, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [18201] "HasBuff" => buff::primary_status_present, predicate(&[EventKind::BuffChanged]);
    [18202] "HasBuff" => buff::any_status_present, incoming_attack_modifier(event_trigger(EventKind::SkillAction, None));
    [18203] "HasBuff" => buff::attack_status_present, behavior_trigger(predicate(&[EventKind::BuffChanged]), DefinitionKey::new(1, "AddBuff"), EventKind::SkillAction, SkillPhase::Immediate);
    [18208] "HasBuff" => buff::any_status_present, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [18301] "HasBuff" => buff::first_status_present, filters_behavior_targets(event_trigger(EventKind::SmallRoundEnd, None));
    [18302] "HasBuff" => buff::first_status_present, event_trigger(EventKind::RoundEnd, None);
    [18304] "HasBuff" => buff::primary_status_present, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [19104] "HasBuffId" => buff::buff_present, defender_setup_after_power_clear(filters_behavior_targets(setup_route(SetupStage::BuffSync, 0, &[])));
    [191041] "HasBuffId" => buff::buff_present, filters_behavior_targets(setup_route(SetupStage::RoundStart, 3, &[]));
    [19105] "HasBuffId" => buff::buff_present, late_round_start_card(filters_behavior_targets(setup_route(SetupStage::AfterRoundStart, 0, &[])), &[ADD_DEVICE_POWER_KEY]);
    [19106] "HasBuffId" => buff::buff_present, filters_behavior_targets(predicate(&[]));
    [19107] "HasBuffId" => buff::buff_present, filters_behavior_targets(event_trigger(EventKind::ActionQueueCommitted, None));
    [19021] "HasBuffId" => buff::buff_present, filters_behavior_targets(predicate(&[EventKind::BuffChanged]));
    [19201] "HasBuffId" => buff::buff_present, reads_psychube_target_at_action_start(filters_behavior_targets(predicate(&[EventKind::BuffChanged])));
    // As a reaction that adds a buff, 「受到携带X的目标攻击时」 fires when the owner is attacked by a
    // carrier, not whenever that buff changes: 14-21 摩根's 忿怒之振翼 119401141 gains 龙之怒 only
    // under the player's attacks (capture 2246), never when its own AoE spreads 灼痕.
    [19204] "HasBuffId" => buff::buff_present, behavior_trigger(incoming_attack_modifier(attack_target_observes(filters_behavior_targets(predicate(&[EventKind::BuffChanged])))), DefinitionKey::new(1, "AddBuff"), EventKind::SkillAction, SkillPhase::Immediate);
    [19205] "HasBuffId" => buff::exact_buff_present, filters_behavior_targets(predicate(&[]));
    [19203, 19901] "HasBuffId" => buff::buff_present, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate)));
    [192032] "HasBuffId" => buff::buff_present, filters_behavior_targets(predicate(&[EventKind::BuffChanged]));
    [19208] "HasBuffId" => buff::buff_present_and_consume, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [19209] "HasBuffId" => buff::buff_present, after_shared_hit(filters_behavior_targets(predicate(&[EventKind::TargetAttacked])));
    [19210] "HasBuffId" => buff::buff_present, filters_behavior_targets(phased_predicate(&[EventKind::SkillAction], SkillPhase::AfterHit));
    [19213] "HasBuffId" => buff::buff_present, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::HitPassives)));
    [192081] "HasBuffId" => buff::buff_present, filters_behavior_targets(phased_predicate(&[EventKind::SkillAction], SkillPhase::AfterDamage));
    [19103 as BUFF_GATE_HAS_ID_KEY] "HasBuffId" => buff::buff_present, filters_behavior_targets(setup_route(SetupStage::BuffGate, 0, &[]));
    [19212] "HasBuffId" => buff::buff_present, filters_behavior_targets(predicate(&[EventKind::BuffChanged]));
    [19302] "HasBuffId" => buff::buff_present, reaction_targets_owner(filters_behavior_targets(event_trigger(EventKind::RoundEnd, None)));
    [19307] "HasBuffId" => buff::buff_present, filters_behavior_targets(event_trigger(EventKind::RoundEndAfterSideFinalExpiry, None));
    [19303] "HasBuffId" => buff::buff_present, reaction_targets_owner(filters_behavior_targets(event_trigger(EventKind::RoundEndEntitySettlement, None)));
    [19304 as ROUND_END_HAS_BUFF_KEY] "HasBuffId" => buff::buff_present, filters_behavior_targets(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [19301] "HasBuffId" => buff::buff_present, filters_behavior_targets(event_trigger(EventKind::SmallRoundEnd, None));
    [19402] "HasBuffId" => buff::buff_present, filters_behavior_targets(predicate(&[]));
    [64208] "HasRejectBuffId" => buff::rejected_buff_id_or_type, filters_behavior_targets(event_trigger(EventKind::BuffRejected, None));
    [56208] "NoBuff" => buff::status_absent, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [56301] "NoBuff" => buff::first_status_absent, filters_behavior_targets(event_trigger(EventKind::SmallRoundEnd, None));
    // Paired with 22209 BeAttacked: 12-11 自动火炮 104331441 "56209#14&22209" ("受到攻击时若不处于吟诵
    // 状态，失去30%生命，激情-5"): official 1715 R4 casts 火炮殉爆效果 104331442 when hit unchanting.
    [56209] "NoBuff" => buff::status_absent, attacked_skills(filters_behavior_targets(predicate(&[EventKind::TargetAttacked])));
    [750101] "PlayerHasBuff" => buff::player_buff_presence, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [750307] "PlayerHasBuff" => buff::player_buff_presence, event_trigger(EventKind::RoundEndAfterFinalSettlement, None);
    [514100] "SelfTeamHasBuffTypeLayerLessThan" => buff::team_buff_type_layer_at_most, setup_route(SetupStage::RoundStartCondition, 100, &[EventKind::BuffChanged]);
    [514012] "SelfTeamHasBuffTypeLayerLessThan" => buff::death_team_buff_type_absent, predicate(&[EventKind::EntityDied]);
    [514104] "SelfTeamHasBuffTypeLayerLessThan" => buff::round_team_buff_type_at_most, setup_route(SetupStage::RoundStartLate, 0, &[]);
    [550102] "AllInBuffByTypeId" => buff::all_targets_buff_type_at_least, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [513101] "SelfTeamHasBuffTypeLayerMoreThan" => buff::team_buff_type_layer_at_least, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [513102] "SelfTeamHasBuffTypeLayerMoreThan" => buff::team_buff_type_layer_at_least, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [513012] "SelfTeamHasBuffTypeLayerMoreThan" => buff::death_team_buff_type_layer, predicate(&[EventKind::EntityDied]);
    // 10-4 巨兽 110030143 `513#2#110030107`: its second ultimate's 【虚脱标记】 layer puts
    // 【虚脱】 110030101 on at once (official 2148 R12).
    [513] "SelfTeamHasBuffTypeLayerMoreThan" => buff::team_buff_type_layer_at_least, reaction_targets_owner(predicate(&[EventKind::BuffAdded, EventKind::BuffChanged]));
    [57201] "NoBuffId" => buff::single_buff_absent, requires_behaviors(strict_arguments(predicate(&[])), &[crate::engine::skill::behavior::registry::SKILL_RATE_UP_KEY, crate::engine::skill::behavior::registry::SUMMON_KEY]);
    [57208] "NoBuffId" => buff::buff_absent, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [57209] "NoBuffId" => buff::buff_absent, attacked_skills(filters_behavior_targets(predicate(&[EventKind::TargetAttacked])));
    [57204] "NoBuffId" => buff::buff_absent, incoming_attack_modifier(filters_behavior_targets(predicate(&[EventKind::BuffChanged])));
    // The after-hit twin of 19210: 9-8H 囚犯的黑影's 为秩序 426000221 gains 激昂 after its damage
    // (official 0135 R1/R6), and 11-5's 坐标回传 530000432 hits after 炮管所向 lands (official 0042).
    [57210] "NoBuffId" => buff::buff_absent, filters_behavior_targets(phased_predicate(&[EventKind::SkillAction], SkillPhase::AfterHit));
    [572081] "NoBuffId" => buff::buff_absent, filters_behavior_targets(phased_predicate(&[EventKind::SkillAction], SkillPhase::AfterDamage));
    [57002] "NoBuffId" => buff::buff_absent, filters_behavior_targets(setup_route(SetupStage::EnterFight, 0, &[]));
    [57012] "NoBuffId" => buff::buff_absent, filters_behavior_targets(predicate(&[]));
    [57100] "NoBuffId" => buff::buff_absent, filters_behavior_targets(setup_route(SetupStage::RoundStart, -1, &[]));
    [57101] "NoBuffId" => buff::buff_absent, filters_behavior_targets(setup_route(SetupStage::RoundStartCondition, 101, &[]));
    [57102] "NoBuffId" => buff::single_buff_absent, filters_behavior_targets(setup_route(SetupStage::RoundStartCondition, 102, &[]));
    [57104] "NoBuffId" => buff::buff_absent, filters_behavior_targets(predicate(&[EventKind::RoundStart]));
    // The 卡邦克鲁 transforms (104320841/941, 104321041) use it alone: after a teammate acts,
    // if the owner has lost its 坚固 (type 1011). Beside 25212 the merged route keeps 25212.
    [57212] "NoBuffId" => buff::buff_list_absent, strict_arguments(event_trigger(EventKind::AllyAction, None));
    [57213] "NoBuffId" => buff::buff_absent, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::HitPassives)));
    [57301] "NoBuffId" => buff::buff_absent, filters_behavior_targets(event_trigger(EventKind::SmallRoundEnd, None));
    [57302] "NoBuffId" => buff::positive_buff_absent, filters_behavior_targets(event_trigger(EventKind::RoundEnd, None));
    // 12-5 甲壳生物 (104331541): 54304&57304#6240522 — no damage this round and no 甲壳质 yet
    // grants one at round end (official 1711 R2; R1 took 734 and R3 already had it: none).
    [54304] "ZeroHurt" => resource::zero_hurt, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [57304] "NoBuffId" => buff::buff_absent, filters_behavior_targets(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [57307] "NoBuffId" => buff::buff_absent, reaction_targets_owner(filters_behavior_targets(event_trigger(EventKind::RoundEndFinalSettlement, None)));
    [539203] "PerSelfTeamTypeType2BuffTypeIdNum" => buff::per_team_status_type_count, predicate(&[EventKind::BuffChanged]);
    [539301] "PerSelfTeamTypeType2BuffTypeIdNum" => buff::per_field_ally_status_type_count, event_trigger(EventKind::SmallRoundEnd, None);
    [51201] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, reads_action_start(event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate)));
    [51402] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    // Judges each target of the action: officially 冷周六's 31160143 fires on
    // her mass ultimate when any enemy it hits carries 石棉鳞片, and gives
    // 【僵硬】 to those enemies only.
    [51203] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, filters_behavior_targets(uses_active_skill_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate))));
    [51210] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [51208] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [51212] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, predicate(&[]);
    [51213] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, predicate(&[]);
    [51301] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::SmallRoundEnd, None);
    [51302] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::RoundEnd, None);
    [51303] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::RoundEndEntitySettlement, None);
    [51307] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, reaction_targets_owner(event_trigger(EventKind::RoundEndFinalSettlement, None));
    [535208] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    // 14-21 摩根's 忿怒之振翼 119401141 / 119401158 `535209#119401141#4`: when an attack by a
    // 灼痕 carrier lifts 龙之怒 to 4, it casts at once inside that attack (capture 2246: R5–R7
    // 119401147 and R13 119401159 nested under the player's skill).
    [535209] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, after_shared_hit(event_target_observes(predicate(&[EventKind::TargetAttacked])));
    [535201] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [535210] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [535212] "TypeIdBuffCountMoreThan" => buff::any_target_buff_type_at_least, event_trigger(EventKind::AllyAction, None);
    [535203] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, predicate(&[]);
    [535500] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, predicate(&[]);
    [535104] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, setup_route(SetupStage::RoundStartLate, 0, &[]);
    [535214] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, opposing_team_observes(event_trigger(EventKind::AllyAction, None));
    [535215] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, after_action(event_trigger(EventKind::AllyAction, None));
    [535303] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::RoundEndEntitySettlement, None);
    // 10-13 九重城 110120141: `535#110120104#3` — the hit that brings 施法干扰 to 3 stuns the
    // caster in the same passive step; `535307` clears the 3 layers at round end (official 1119).
    // In 10-9's `49#110080101&535#110080102#N` it only gates the BuffIdDel trigger.
    [535] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, reaction_targets_owner(predicate(&[EventKind::BuffAdded, EventKind::BuffChanged]));
    [535307] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, reaction_targets_owner(event_trigger(EventKind::RoundEndFinalSettlement, None));
    [535304] "TypeIdBuffCountMoreThan" => buff::buff_type_pair_at_least, predicate(&[]);
    [537103] "HasTypeIdBuffTotalCountMoreThan" => buff::positive_buff_type_at_least, setup_route(SetupStage::RoundStart, 1, &[]);
    [537104] "HasTypeIdBuffTotalCountMoreThan" => buff::positive_buff_type_at_least, defender_setup_after_power_clear(setup_route(SetupStage::RoundStartLate, 0, &[]));
    [537201] "HasTypeIdBuffTotalCountMoreThan" => buff::positive_buff_type_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [537203] "HasTypeIdBuffTotalCountMoreThan" => buff::positive_buff_type_at_least, predicate(&[]);
    [537208] "HasTypeIdBuffTotalCountMoreThan" => buff::positive_buff_type_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [504208] "HasTypeIdBuffEqual" => buff::buff_type_equal, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    // 12-22 隆冬的盗作 hidden passive 104331006: at its round start the 轰鸣无间 stage equal to the
    // buff's layers (1/2/3), and at 4 layers the buff is dispelled at small round end.
    [504102] "HasTypeIdBuffEqual" => buff::buff_type_equal, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [504301] "HasTypeIdBuffEqual" => buff::buff_type_equal, event_trigger(EventKind::SmallRoundEnd, None);
    [536208] "TypeIdBuffCountLessThan" => buff::buff_type_at_most, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [536201] "TypeIdBuffCountLessThan" => buff::buff_type_at_most, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [536210] "TypeIdBuffCountLessThan" => buff::buff_type_at_most, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [82201] "HasTypeIdBuffLessThan" => buff::buff_type_at_most, reads_action_start(event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate)));
    [512032, 51004] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, predicate(&[EventKind::BuffChanged]);
    [51002] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, setup_route(SetupStage::EnterFight, 0, &[]);
    [51102] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [51103] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, setup_route(SetupStage::RoundStart, 1, &[]);
    [511201] "HasTypeBuffIdsMoreThan" => buff::buff_status_at_least, predicate(&[EventKind::BuffChanged]);
    // Rule 1015 灾祸献祭 (70010 → 65010 `42102#3#2,4,6`, a passive on every unit): official H1-8
    // capture 2234 R1 cleanses each enemy holding at least 3 debuffs of types 2/4/6 at its side's
    // round start (5, 3 and 4 removed); one debuff (R2/R3) does not.
    [42102] "HasTypeBuffMoreThan" => buff::visible_stacked_status_types_at_least, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [3302] "LifeMoreThanTarget" => hp::life_more_than_target, event_trigger(EventKind::RoundEnd, None);
    [4201] "LifeLessThanTarget" => hp::life_less_than_target, attack_only(event_trigger(EventKind::SkillEffectStarted, Some(SkillPhase::Immediate)));
    [42201] "HasTypeBuffMoreThan" => buff::visible_status_threshold, attack_only(event_trigger(EventKind::SkillEffectStarted, Some(SkillPhase::Immediate)));
    [42203] "HasTypeBuffMoreThan" => buff::visible_stacked_status_types_at_least, reaction_targets_causing_frame(skip_energy_cards(event_trigger(EventKind::SkillEffectsPrepared, Some(SkillPhase::Immediate))));
    [42209] "HasTypeBuffMoreThan" => buff::visible_stacked_status_types_at_least, after_shared_hit(predicate(&[EventKind::TargetAttacked]));
    // 叉子与蛋糕 (10603) 1171001: each 【状态异常】 (category 6) type on the holder adds 20% damage taken.
    [42204] "HasTypeBuffMoreThan" => buff::visible_stacked_status_types_at_least, incoming_attack_modifier(predicate(&[]));
    // 纪实摄影 (10213) 301712: the 【脆弱】 half of "at least 2 【属性提升】【状态增益】" (42208 gives 【石化】).
    [42210] "HasTypeBuffMoreThan" => buff::visible_stacked_status_types_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    // Counted like 42201/42304 (same condition type): kinds or layers of the buff types whose
    // own status is listed.
    [42208] "HasTypeBuffMoreThan" => buff::visible_stacked_status_types_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    // Round end: 10-22's 110160145 casts 守护圣所 once per 2/4/6 "kinds or layers" of
    // 状态异常 on the 乐园回响 holder. Captures 1024 + 1040 (16 rounds) count buff types whose
    // own status is 6, stacked ones (深寒) by layer; 护盾 (status 7, include 6) is not counted.
    [42304] "HasTypeBuffMoreThan" => buff::visible_stacked_status_types_at_least, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [43203] "HasTypeBuffLessThan" => buff::visible_stacked_status_at_most, predicate(&[]);
    [512210] "HasTypeBuffIdsLessThan" => buff::buff_status_at_most, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    // 51213999 = the 213 "ally attacked" check made after that hit's own slots (the stack its
    // 22213 slot just added): 兔毛手袋 30470171, 野树莓 31250144 and 303052018 all read
    // "己方受到攻击后/时 …". Official 5-20 (1109): the stack left by a stunned 兔毛手袋 in R3 is
    // spent at the next ally hit in R4 (step 12), not when 不战之约 lands on 小叶尼塞 earlier.
    [51213999] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, after_hit_observers(ally_of_attacked_target_observes(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit))));
    [51104] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, setup_in_side_frame(setup_route(SetupStage::RoundStart, 4, &[EventKind::BuffChanged]));
    [51106] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, setup_route(SetupStage::CardSetup, 0, &[EventKind::BuffChanged]);
    [61201] "PerBuffIdCount" => buff::per_buff_id_count, uses_active_skill_targets(predicate(&[EventKind::BuffChanged]));
    [61102] "PerBuffIdCount" => buff::per_buff_id_count, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [61203] "PerBuffIdCount" => buff::per_buff_id_count, uses_active_skill_targets(predicate(&[EventKind::BuffChanged]));
    [61302] "PerBuffIdCount" => buff::each_buff_id_layer, event_trigger(EventKind::RoundEnd, None);
    [667302] "PerBuffLayerByTeamX" => team_buff_layers::parse, reaction_targets_owner(event_trigger(EventKind::RoundEnd, None));
    [59203] "PerBuffId" => buff::per_buff_entry, predicate(&[EventKind::BuffChanged]);
    [59302] "PerBuffId" => buff::per_buff_id, event_trigger(EventKind::RoundEnd, None);
    [61208] "PerBuffIdCount" => buff::per_buff_id_count, uses_active_skill_targets(matching_buff_act_owns_behavior(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage))));
    [61210 as AFTER_HIT_BUFF_ID_COUNT_KEY] "PerBuffIdCount" => buff::per_buff_id_count, uses_active_skill_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit)));
    [85201] "PerBuffTypeCountGroupByTypeId" => buff::status_category_type_count, requires_behaviors(strict_arguments(predicate(&[])), &[crate::engine::skill::behavior::registry::ATTR_FIX_KEY]);
    [85203 as PER_STATUS_TYPE_COUNT_KEY] "PerBuffTypeCountGroupByTypeId" => buff::per_distinct_status_type_count, predicate(&[EventKind::BuffChanged]);
    // "目标每处于1个【中毒】": counted on the target being hit, also in a mass attack. Official
    // 2026-12-13 1915 001556: 八灵震慴·影 with 6 中毒 on each of three targets dealt +60% on
    // each hit; summing the whole group gave +180% (all three hits 46% too high).
    [669203] "PerBuffGroupCount" => buff::per_buff_group_count, uses_active_skill_targets(predicate(&[EventKind::BuffChanged]));
    [651103] "PerBullet" => buff::per_bullet, setup_route(SetupStage::RoundStart, 1, &[]);
    [651203] "PerBullet" => buff::per_bullet, uses_active_skill_targets(predicate(&[EventKind::BuffChanged]));
    [651210] "PerBullet" => buff::per_bullet, uses_active_skill_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit)));
    [518203] "PerHasBuffTypeLayer" => buff::per_type_layer, predicate(&[EventKind::BuffChanged]);
    [518210] "PerHasBuffTypeLayer" => buff::per_type_layer, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [77203] "HasBuffGroup" => buff::buff_group, filters_behavior_targets(predicate(&[EventKind::BuffChanged]));
    [77208] "HasBuffGroup" => buff::buff_group, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [78208] "NoBuffGroup" => buff::no_buff_group, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [1007204] "FromBuffAndToBuff" => buff::from_and_to_buff, incoming_attack_modifier(predicate(&[EventKind::BuffChanged]));
    [701201] "HasMasterHalo" => buff::master_halo, predicate(&[EventKind::BuffChanged]);
    [701203] "HasMasterHalo" => buff::master_halo, predicate(&[EventKind::BuffChanged]);
    [701210] "HasMasterHalo" => buff::master_halo, predicate(&[EventKind::BuffChanged]);
    [701212] "HasMasterHalo" => buff::master_halo, predicate(&[EventKind::BuffChanged]);
    [501203] "UseHurtSkill" => active_skill::hurt_skill, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [501201] "UseHurtSkill" => active_skill::hurt_skill, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [501208] "UseHurtSkill" => active_skill::hurt_skill, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [5012081] "UseHurtSkill" => active_skill::hurt_skill, uses_hit_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [501209] "UseHurtSkill" => active_skill::hurt_skill, attacked_skills(once_per_action(event_target_observes(event_trigger(EventKind::TargetAttacked, None))));
    [25209] "UseExSkill" => trigger::incoming_ultimate, attacked_skills(once_per_action(event_target_observes(event_trigger(EventKind::TargetAttacked, None))));
    [645209] "Hurt" => active_skill::hurt_skill, attacked_skills(predicate(&[EventKind::TargetAttacked]));
    [501210 as AFTER_HIT_ATTACK_KEY] "UseHurtSkill" => active_skill::hurt_skill, uses_inherited_skill_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit)));
    [501212 as ALLY_HURT_SKILL_KEY] "UseHurtSkill" => active_skill::hurt_skill, reaction_targets_causing_frame(event_trigger(EventKind::AllyAction, None));
    [691212] "HasBuffGroupAndActiveUseHurtSkill" => active_skill::attack_target_buff_group, reaction_targets_causing_frame(event_trigger(EventKind::AllyAction, None));
    [507201] "UseSkillId" => active_skill::skill_id, event_trigger(EventKind::SkillAction, None);
    [615201] "CanUseSkill" => active_skill::can_use_skill, predicate(&[]);
    [578] "TeamInjuryCountRound" => injury::round_count, predicate(&[EventKind::SkillAction]);
    [629210] "TeammateInjuryCount" => injury::teammate_count::<false>, event_trigger(EventKind::SkillAction, None);
    [630212] "TeammateInjuryCountNotReset" => injury::teammate_count::<true>, event_trigger(EventKind::AllyAction, None);
    [618012] "TeammateAliveOrDyingNumNoSp" => entity_count::teammates_alive_or_dying_without_special, predicate(&[EventKind::EntityDied]);
    [616012] "TeammateAliveNumNoSp" => entity_count::teammates_without_special, predicate(&[EventKind::EntityDied]);
    [617012] "TeammateAliveOrDying" => entity_count::other_teammate_alive_or_dying, predicate(&[EventKind::EntityDied]);
    [73102] "TeammateAliveNum" => entity_count::teammates_equal, qualifies_driver(setup_route(SetupStage::RoundStartCondition, 102, &[]), ROUND_START_CONDITION_KEY);
    [73104] "TeammateAliveNum" => entity_count::teammates_up_to_three, setup_route(SetupStage::RoundStartLate, 0, &[EventKind::EntityDied]);
    [73301] "TeammateAliveNum" => entity_count::teammates_equal, event_trigger(EventKind::SmallRoundEnd, None);
    [73302] "TeammateAliveNum" => entity_count::teammates_equal, event_trigger(EventKind::RoundEnd, None);
    [73304] "TeammateAliveNum" => entity_count::teammates_equal, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [73203] "TeammateAliveNum" => entity_count::teammates_equal, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [73208] "TeammateAliveNum" => entity_count::teammates_equal, uses_hit_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [73210] "TeammateAliveNum" => entity_count::teammates_up_to_three, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [583004] "AccTeamAddBuffCountByBuffId" => buff::team_added_count, reaction_targets_owner(predicate(&[EventKind::BuffAdded, EventKind::BuffChanged]));
    [761004] "AccTeamAddBuffLayerByBuffTypeId" => buff::team_enemy_layers, team_buff_layer_reward(predicate(&[EventKind::TeamBuffLayersSettled]));
    [581] "AccAddBuffCountByBuffId" => buff::owner_added_count, reaction_targets_owner(predicate(&[EventKind::BuffAdded, EventKind::BuffChanged]));
    [730004] "AccAddBuffCountByBuffTypeIdAllEffect" => buff::owner_added_single_type, after_field_level_skill(event_target_observes(reaction_targets_owner(predicate(&[EventKind::BuffAdded, EventKind::BuffChanged]))));
    [730212] "AccAddBuffCountByBuffTypeIdAllEffect" => buff::owner_added_type_count, in_causing_frame(reaction_targets_owner(predicate(&[EventKind::BuffAdded, EventKind::BuffChanged])));
    [581307] "AccAddBuffCountByBuffId" => buff::buff_id_at_least, event_trigger(EventKind::RoundEndFinalSettlement, None);
    [579018] "ExPointIncrChange" => resource::self_ex_point_increase, reaction_targets_owner(before_publish(event_trigger(EventKind::ExPointChanged, None)));
    [579023] "ExPointIncrChange" => resource::other_ally_ex_point_increase, reaction_targets_owner(before_publish(event_trigger(EventKind::ExPointChanged, None)));
    [40] "LostExPoint" => resource::ex_point_lost, event_trigger(EventKind::ExPointChanged, None);
    [566] "PowerUseAddBuff" => resource::power_use_add_buff, after_skill(reaction_targets_owner(event_trigger(EventKind::EurekaChanged, None)));
    [660008 as PER_DECR_EX_POINT_KEY] "PerDecrExPoint" => resource::ex_point_decrease, moxie_spend_targets(before_publish(event_trigger(EventKind::ExPointChanged, None)));
    [721017] "CurEntityPowerDel" => resource::current_entity_power_decrease, reaction_targets_owner(event_trigger(EventKind::EurekaChanged, None));
    [724304] "OverFlowPower" => resource::power_overflow, event_trigger(EventKind::RoundEndAfterSettlement, None);
    [725304] "ComsumePower" => resource::power_consumed, event_trigger(EventKind::RoundEndAfterSettlement, None);
    [713203] "AssistBossLostPowerDifference" => resource::assist_boss_lost_power_difference, strict_arguments(event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate)));
    [726203] "BloodPoolValue" => resource::blood_pool_value, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [726103] "BloodPoolValue" => resource::blood_pool_value, event_trigger(EventKind::RoundEnd, None);
    [726210] "BloodPoolValue" => resource::blood_pool_value, predicate(&[]);
    [589] "PowerIncrChange" => resource::power_increase, reaction_targets_owner(event_trigger(EventKind::EurekaChanged, None));
    [749301] "PowerRatio" => resource::power_ratio, event_trigger(EventKind::SmallRoundEnd, None);
    [749209] "PowerRatio" => resource::power_ratio, attacked_skills(predicate(&[EventKind::TargetAttacked]));
    [678100] "ProgressFull" => resource::legacy_progress_full, predicate(&[]);
    [678102] "ProgressFull" => resource::legacy_progress_full, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [1010301] "ProgressValue" => resource::fight_progress_value, reaction_targets_owner(event_trigger(EventKind::DefenderActionPhaseStart, None));
    [1010302] "ProgressValue" => resource::fight_progress_value, reaction_targets_owner(event_trigger(EventKind::RoundEnd, None));
    [1010012] "ProgressValue" => resource::fight_progress_value, event_target_observes(reaction_targets_owner(event_trigger(EventKind::EntityDied, None)));
    [793002] "Level" => player::level, setup_route(SetupStage::EnterFight, 0, &[]);
    [1010003] "ProgressValue" => resource::progress_complete, predicate(&[]);
    // 14-4 决斗 settlement `1010307#12#1#100` / `1010307#12#2#99`: who won the duel bar, read
    // together with 535307's round-end settlement (capture 2124: bar 70 at R3 → the boss wins).
    [1010307] "ProgressValue" => resource::fight_progress_value, predicate(&[]);
    [1010004] "ProgressValue" => resource::progress_band, predicate(&[]);
    [790203] "UnnamedCardAnchor" => card::anchor_later, predicate(&[]);
    [790210] "UnnamedCardAnchor" => card::anchor_earlier, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [708203] "HandCardHasSkillId" => card::hand_skill_presence_one, reads_action_start(predicate(&[]));
    [710301] "PerHandCardHasSkillId" => card::hand_skill_presence, event_trigger(EventKind::SmallRoundEnd, None);
    [622304] "RoundUseSkillLevel" => card::round_used_minimum_rank, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [745304] "ExPointMax" => resource::ex_point_full, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [571017] "LostPower" => resource::lost_power, child_targets_event(reaction_targets_owner(event_trigger(EventKind::EurekaChanged, None)));
    [788210 as OWNER_CONDUIT_CURRENT_COST_KEY] "PerDeviceCurrCost" => resource::owner_conduit_current_cost, in_causing_frame(reaction_targets_owner(event_trigger(EventKind::ConduitActivated, None)));
    [788212] "PerDeviceCurrCost" => resource::team_conduit_current_cost, psychube_after_action(reaction_targets_causing_frame(event_trigger(EventKind::ConduitActivated, None)));
    [792208 as DEVICE_CAST_KEY] "UseDeviceSkill" => active_skill::device_cast, reaction_targets_causing_frame(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [792209] "UseDeviceSkill" => active_skill::device_hurt_skill, after_shared_hit(event_trigger(EventKind::TargetAttacked, None));
    [811210] "ActiveUseQTESkill" => active_skill::qte_skill, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [811212] "ActiveUseQTESkill" => active_skill::qte_skill, reaction_targets_causing_frame(event_trigger(EventKind::AllyAction, None));
    [786203] "PerDeviceCounter" => conduit::counter, predicate(&[EventKind::ConduitActivated]);
    [786303] "PerDeviceCounter" => conduit::counter, event_trigger(EventKind::RoundEnd, None);
    [787103] "DeviceExPoint" => conduit::ex_point, setup_route(SetupStage::RoundStart, 1, &[]);
    [787105] "DeviceExPoint" => conduit::ex_point, late_round_start_card(setup_route(SetupStage::AfterRoundStart, 0, &[]), &[ADD_BUFF_KEY, SET_DEVICE_SKILL_INDEX_KEY]);
    [794103] "DeviceSkillIndex" => conduit::selected_group, setup_route(SetupStage::RoundStart, 1, &[]);
    [794107] "DeviceSkillIndex" => conduit::selected_group, in_independent_frame(event_trigger(EventKind::ActionQueueCommitted, None));
    [794210] "DeviceSkillIndex" => conduit::selected_group, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [591, 592, 593] "None" => none::healed, event_trigger(EventKind::HpHealed, None);
    [41] "DamagePercentMoreThan" => hp::hit_damage_percent_more_than, attacked_skills(event_trigger(EventKind::TargetAttacked, None));
    [613026, 613403] "PerTeamEntityExitCount" => lifecycle::team_entity_exited, once_per_event_batch(after_settlement(reaction_targets_owner(event_trigger(EventKind::EntityDied, None))));
    [520203, 520210] "SummonedNumMoreThan" => entity_count::summoned_at_least, predicate(&[EventKind::SummonChanged]);
    [525102] "SummonedNumEqual" => entity_count::mature_summoned_equal, setup_route(SetupStage::RoundStartCondition, 102, &[EventKind::SummonChanged]);
    [525104] "SummonedNumEqual" => entity_count::summoned_equal, setup_route(SetupStage::RoundStart, 1, &[EventKind::SummonChanged]);
    [525203, 525210] "SummonedNumEqual" => entity_count::summoned_equal, predicate(&[EventKind::SummonChanged]);
    [525212] "SummonedNumEqual" => entity_count::summoned_equal, event_trigger(EventKind::AllyAction, None);
    [697101] "TeamLostHpPercent" => hp::team_lost_hp, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [522203, 522210] "GroupSummonedNumMoreThan" => entity_count::group_summoned_at_least, predicate(&[EventKind::SummonChanged]);
    [5462032] "EnemyNumIncludeSpMoreThan" => entity_count::enemies_with_special_at_least, predicate(&[]);
    [546208] "EnemyNumIncludeSpMoreThan" => entity_count::enemies_with_special_at_least, predicate(&[]);
    [546210] "EnemyNumIncludeSpMoreThan" => entity_count::enemies_with_special_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [548201, 548903] "EnemyNumIncludeSpEqual" => entity_count::enemies_with_special_equal, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [548210] "EnemyNumIncludeSpEqual" => entity_count::enemies_with_special_equal, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [717210] "TargetCount" => entity_count::target_count, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [5472032] "EnemyNumIncludeSpLessThan" => entity_count::enemies_with_special_at_most, predicate(&[]);
    [1011201] "EnemyAliveNum" => entity_count::enemy_alive, event_trigger(EventKind::SkillAction, None);
    [1011208] "EnemyAliveNum" => entity_count::enemy_alive, predicate(&[]);
    [74210] "MonsterAliveNumMoreThan" => entity_count::alive_allied_model_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [595002] "TargetIncludeHero" => target_identity::target_model, setup_route(SetupStage::EnterFight, 0, &[]);
    [595101] "TargetIncludeHero" => target_identity::positive_target_model, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [595203] "TargetIncludeHero" => target_identity::condition_target_model, attack_only(event_trigger(EventKind::SkillEffectsPrepared, Some(SkillPhase::Immediate)));
    [595210] "TargetIncludeHero" => target_identity::positive_active_skill_source_model, predicate(&[]);
    [1000212] "TeamContainHero" => target_identity::team_contains_model, predicate(&[]);
    [643004] "HasConditionTarget" => target_identity::team_model_presence, predicate(&[]);
    // 阿利克西欧斯's 31220148 gates its 【刺杀】 reaction on Ezio/Kassandra.
    [643212] "HasConditionTarget" => target_identity::team_model_presence, predicate(&[]);
    [585208] "TargetIsSelf" => target_identity::target_is_self, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [586208] "TargetIsTeamNoMe" => target_identity::target_is_ally_not_self, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [16002] "TargetCareer" => career::target_career, filters_behavior_targets(setup_route(SetupStage::EnterFight, 0, &[]));
    [16021] "TargetCareer" => career::target_career, setup_route(SetupStage::BattleStart, 0, &[]);
    [16101] "TargetCareer" => career::target_career, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [16204] "TargetCareer" => career::target_career, predicate(&[]);
    [762005] "BattleTagNum" => battle_tag::parse, setup_route(SetupStage::EnterFight, 0, &[]);
    [762021] "BattleTagNum" => battle_tag::parse, setup_route(SetupStage::BattleStart, 0, &[]);
    [1021002] "BattleTagCheck" => battle_tag::present, setup_route(SetupStage::EnterFight, 0, &[]);
    [1021101] "BattleTagCheck" => battle_tag::present, predicate(&[]);
    [1021203 as CAST_BATTLE_TAG_KEY] "BattleTagCheck" => battle_tag::present, predicate(&[]);
    [1022203] "Rouge2AttrExRand" => parse::rouge2_cast_attribute_random, predicate(&[]);
    [1022101] "Rouge2AttrExRand" => parse::rouge2_attribute_random, per_owned_passive_v7(setup_route(SetupStage::RoundStartCondition, 101, &[]));
    [10211061] "BattleTagCheck" => battle_tag::present, shows_empty_cast(in_shared_independent_frame(reaction_targets_owner(event_trigger(EventKind::ActionQueueSubmitted, None))));
    [1021303] "BattleTagCheck" => battle_tag::round_end_ultimate, requires_behaviors(reaction_targets_owner(event_trigger(EventKind::RoundEndEntitySettlement, None)), &[crate::engine::skill::behavior::registry::FREE_ULTIMATE_KEY]);
    [1022303 as ROUND_END_ROUGE2_CHANCE_KEY] "Rouge2AttrExRand" => parse::rouge2_round_end_attribute_random, predicate(&[]);
    [10221061] "Rouge2AttrExRand" => parse::rouge2_attribute_random, predicate(&[]);
    [1021209] "BattleTagCheck" => battle_tag::present, after_shared_hit(predicate(&[EventKind::TargetAttacked]));
    [762103] "BattleTagNum" => battle_tag::parse, setup_route(SetupStage::RoundStart, 1, &[]);
    [760212] "CurUseCardEnchant" => card::current_enchant, event_trigger(EventKind::AllyAction, None);
    [760402] "CurUseCardEnchant" => card::current_enchant, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [16010, 16203] "TargetCareer" => career::target_career, predicate(&[]);
    [16210] "TargetCareer" => career::target_career, filters_behavior_targets(predicate(&[]));
    [36021] "HeroReal" => parse::hero_reality, setup_route(SetupStage::BattleStart, 0, &[]);
    [37021] "HeroMagic" => parse::hero_mental, setup_route(SetupStage::BattleStart, 0, &[]);
    [508104] "CareerCheck" => career::parse_career_check, with_attacker_setup_override(setup_route(SetupStage::RoundStart, 1, &[]), SetupStage::RoundStartLate, 0);
    [516101] "HasTargetCareerNum" => career::target_team_career_count, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [565104] "EnemyHighestTypeIdBuffCountMoreThan" => buff::enemy_highest_buff_type_at_least, predicate(&[]);
    [508208] "CareerCheck" => career::parse_career_check, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [508212] "CareerCheck" => career::parse_career_check, event_trigger(EventKind::AllyAction, None);
    [517010] "PerHasTargetCareer" => career::per_team_career_count, setup_route(SetupStage::OpeningSync, 0, &[]);
    [650002, 650102] "PerHasTargetCareerList" => career::parse_per_target_career_count, setup_route(SetupStage::EnterFight, 0, &[]);
    [621002] "CareerNatureHeroNum" => career::natural_ally_count, setup_route(SetupStage::EnterFight, 0, &[]);
    [562002] "CareerGroupHeroCountGE" => career::team_career_count_at_least, setup_route(SetupStage::EnterFight, 0, &[]);
    [562101] "CareerGroupHeroCountGE" => career::team_career_count_at_least, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [562304] "CareerGroupHeroCountGE" => career::team_career_count_at_least, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [560100] "CareerGroupHeroCountLE" => career::team_career_count_at_most, setup_route(SetupStage::RoundStartCondition, 100, &[]);
    [560304] "CareerGroupHeroCountLE" => career::team_career_count_at_most, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [573002] "PerTeamOtherEntityDmgType" => entity_count::other_ally_damage_type, setup_route(SetupStage::EnterFight, 0, &[]);
    [17] "TeammateDead" => entity_count::teammate_dead, reaction_targets_owner(event_trigger(EventKind::EntityDied, None));
    [17012] "TeammateDead" => entity_count::teammate_dead, event_trigger(EventKind::EntityDied, None);
    [86] "EnemyDead" => entity_count::enemy_dead, reaction_targets_owner(event_trigger(EventKind::EntityDied, None));
    [11210 as SKILL_KILL_COUNT] "SingleKillNum" => entity_count::single_kill, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [99210] "PerKillNum" => entity_count::per_kill, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    // 梁月's 八灵震慴: once per 宣威/安众 the cast spent. 203 sizes the attack, 210 hands out
    // 驱厉 after the hit (official captures 2026-12-12/13: +1 layer per point, 30 at most).
    [703203] "PerRedOrBlue" => red_or_blue::per_spend, predicate(&[]);
    [703210] "PerRedOrBlue" => red_or_blue::per_spend, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [992101] "PerKillNum" => entity_count::per_kill, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [8 as ENTITY_DEAD_KEY] "Dead" => lifecycle::entity_dead, condition_target_observes(side_reaction_frame(reaction_targets_event(event_trigger(EventKind::EntityDied, None))));
    [812 as OWNER_DEATH_EVENT_KEY] "Dead" => lifecycle::entity_dead, uses_event_subject(condition_target_observes(reaction_targets_owner(event_trigger(EventKind::EntityDied, None))));
    [648003, 648009] "SelfExit" => lifecycle::entity_dead, event_target_observes(reaction_targets_owner(event_trigger(EventKind::EntityDied, None)));
    [24102] "TeammateAlive" => entity_count::teammate_alive, qualifies_driver(event_trigger(EventKind::RoundStart, None), ROUND_TRANSITION_INTERVAL_KEY);
    // 208/201: 10-4's 激昂 110030111 gave a minion buff 301 while minions lived (captures
    // 1114, 1128); the other points follow their siblings (19101, 19104, 57204, 19209, 18304).
    [24208] "TeammateAlive" => entity_count::teammate_alive, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [24201] "TeammateAlive" => entity_count::teammate_alive, predicate(&[EventKind::EntityDied]);
    [24101] "TeammateAlive" => entity_count::teammate_alive, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [24104] "TeammateAlive" => entity_count::teammate_alive, setup_route(SetupStage::BuffSync, 0, &[]);
    [24204] "TeammateAlive" => entity_count::teammate_alive, incoming_attack_modifier(predicate(&[EventKind::EntityDied]));
    [24209] "TeammateAlive" => entity_count::teammate_alive, predicate(&[EventKind::TargetAttacked]);
    [24304] "TeammateAlive" => entity_count::teammate_alive, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [524302] "GroupSummonedNumEqual" => entity_count::group_summoned_equal, event_trigger(EventKind::RoundEnd, None);
    [726304] "BloodPoolValue" => resource::blood_pool_value, event_trigger(EventKind::RoundEndAfterSettlement, None);
    [649, 649203, 649210] "TriggerBullet" => trigger::parse_buff_feature, event_trigger(EventKind::BuffFeatureTriggered, None);
    [
        741000, 741002, 741100, 741101, 741102, 741103, 741104, 741105, 741106,
        741201, 741202, 741203, 741204, 741205, 741206, 741207, 741208, 741209,
        741210, 741211, 741212, 741213, 741301, 741302, 741303, 741304, 741305,
        741306, 741307, 741401, 741402,
    ] "TriggerTypeBullet" => trigger::parse_buff_feature, event_trigger(EventKind::BuffFeatureTriggered, None);
    [46301, 46303, 46307] "NoActRound" => trigger::parse_no_action_round, event_trigger(EventKind::NoActionRound, None);
    [46304 as NO_ACTION_ROUND_KEY] "NoActRound" => trigger::parse_no_action_round, event_trigger(EventKind::RoundEndAfterSettlement, None);
    [661307] "NoActionUnit" => no_action_unit::parse, reaction_targets_owner(event_trigger(EventKind::RoundEndFinalSettlement, None));
    [22202] "BeAttacked" => trigger::parse_target_attacked, after_shared_hit(event_trigger(EventKind::TargetAttacked, None));
    // 6-24 心灵余烬 1173003: 22204 + 10004#205#-500 cuts every hit on the holder by 50% (official capture).
    [22204] "BeAttacked" => trigger::parse_target_attacked, incoming_attack_modifier(after_shared_hit(event_trigger(EventKind::TargetAttacked, None)));
    [22211] "BeAttacked" => trigger::parse_target_attacked, released_target_hit(event_trigger(EventKind::TargetAttacked, None));
    [22209] "BeAttacked" => trigger::parse_target_attacked, battle_rule_after_shared_hit(event_trigger(EventKind::TargetAttacked, None));
    // Upstream's timing set for 22213/535214/535215; our earlier set (HitPassives before publish,
    // 535214 on TargetAttacked) replayed identically on every 兔毛手袋/哑谜 capture (12-18).
    [22213] "BeAttacked" => trigger::parse_ally_attacked, after_hit_observers(ally_of_attacked_target_observes(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit))));
    [695213] "ShareDamage" => trigger::parse_share_damage, after_hit_observers(repeats_per_share_recipient(once_per_event_batch(event_trigger(EventKind::DamageShared, None))));
    [1001203] "Assassinate" => trigger::parse_assassinate, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [1001204] "Assassinate" => trigger::parse_assassinate, event_trigger(EventKind::SkillAction, None);
    [1001208] "Assassinate" => trigger::parse_assassinate, in_causing_frame(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [1001210] "Assassinate" => trigger::parse_assassinate, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [1001212] "Assassinate" => trigger::parse_assassinate, psychube_requires_synchronization_damage(reaction_targets_causing_frame(team_observes(event_trigger(EventKind::AllyAction, None))));
    [791210] "ToBrokenEnemy" => trigger::parse_target_guard_broken, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [25201] "UseExSkill" => trigger::action_ultimate, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [25203] "UseExSkill" => trigger::parse_use_ex_skill_slot, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [25204] "UseExSkill" => trigger::incoming_ultimate, incoming_attack_modifier(attack_target_observes(event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate))));
    [25208] "UseExSkill" => trigger::parse_use_ex_skill, qualifies_driver(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)), DEVICE_CAST_KEY);
    [25210 as AFTER_ULTIMATE_KEY] "UseExSkill" => trigger::after_ultimate, reaction_targets_delegated_anchor(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit)));
    [564210] "BurnOverflow" => buff::main_burn_overflow, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [564203] "BurnOverflow" => buff::burn_overflow, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [25212] "UseExSkill" => trigger::action_ultimate, event_trigger(EventKind::AllyAction, None);
    // 10-4's 基金会的支援 110030133: after an opposing ultimate, as the last step of it, aimed at
    // its caster (official 1134: /1.32 under 小瑞安侬's 唱予无忧之诗).
    [25213] "UseExSkill" => trigger::action_ultimate, reaction_targets_event_source(after_skill(opposing_team_observes(event_trigger(EventKind::SkillAction, Some(SkillPhase::HitPassives)))));
    [720212] "TeammateUseExSkill" => trigger::parse_teammate_use_ex_skill, reaction_targets_delegated_anchor(event_trigger(EventKind::AllyAction, None));
    [737212] "IsEffectEntity" => target_identity::active_skill_source, reaction_targets_causing_frame(predicate(&[EventKind::AllyAction]));
    [502212 as ACTIVE_ALLY_USE_SKILL_KEY] "ActiveUseSkill" => active_skill::active_ally_use, reaction_targets_causing_frame(ally_action_buff_grant(event_trigger(EventKind::AllyAction, None)));
    [502213] "ActiveUseSkill" => active_skill::active_source_use, filters_behavior_targets(reaction_targets_event_source(latest_holder_grant(after_skill(opposing_team_observes(event_trigger(EventKind::SkillAction, Some(SkillPhase::HitPassives)))))));
    [620212] "CurrSkillLevel" => active_skill::judged_rank, event_trigger(EventKind::AllyAction, None);
    [502203 as IMMEDIATE_ACTIVE_USE_KEY] "ActiveUseSkill" => active_skill::active_use, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [502202] "ActiveUseSkill" => active_skill::active_use, incoming_attack_modifier(attack_target_observes(event_trigger(EventKind::SkillEffectStarted, Some(SkillPhase::Immediate))));
    [502208] "ActiveUseSkill" => active_skill::active_use, self_origin_damage_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [502210] "ActiveUseSkill" => active_skill::active_use, reaction_targets_causing_frame(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit)));
    [659212] "UseSkill" => active_skill::use_skill, event_trigger(EventKind::AllyAction, None);
    [66203] "UseSpecificSkill" => active_skill::specific_skill, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [66208] "UseSpecificSkill" => active_skill::specific_skill, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [66209] "UseSpecificSkill" => active_skill::received_specific_skill, after_shared_hit(predicate(&[EventKind::TargetAttacked]));
    [66210] "UseSpecificSkill" => active_skill::specific_skill, predicate(&[EventKind::SkillAction]);
    [662201] "ActiveUseSkillId" => active_skill::skill_id, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [662203] "ActiveUseSkillId" => active_skill::skill_id, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [6622032] "ActiveUseSkillId" => active_skill::skill_id, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [662208] "ActiveUseSkillId" => active_skill::skill_id, uses_active_skill_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [662210] "ActiveUseSkillId" => active_skill::skill_id, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [403201, 403208] "SkillExtraType" => extra::active_action, predicate(&[]);
    [403203] "SkillExtraType" => extra::active_action, event_trigger(EventKind::SkillEffectStarted, Some(SkillPhase::Immediate));
    [403210] "SkillExtraType" => extra::active_action, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [626208] "ActionSkillExtraType" => extra::active_action_after_damage_kinds, uses_hit_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [626210] "ActionSkillExtraType" => extra::active_action_kinds, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [403212] "SkillExtraType" => extra::skill_extra_type, event_trigger(EventKind::AllyAction, None);
    [626212] "ActionSkillExtraType" => extra::action_skill_extra_type, event_trigger(EventKind::AllyAction, None);
    [656212] "SelfBuffTypeTargetBuffTypes" => buff::self_buff_type_target_buff_types, filters_behavior_targets(event_trigger(EventKind::AllyAction, None));
    [180203] "PowerCompare" => resource::power_compare, event_trigger(EventKind::SkillEffectStarted, Some(SkillPhase::Immediate));
    [180208] "PowerCompare" => resource::power_compare, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [180210] "PowerCompare" => resource::power_compare, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [180212999] "PowerCompare" => resource::power_compare, late_ally_action(team_observes(event_trigger(EventKind::AllyAction, None)));
    [180213] "PowerCompare" => resource::positive_power_compare, opposing_team_observes(event_trigger(EventKind::AllyAction, None));
    [180213999] "PowerCompare" => resource::power_compare, late_ally_action(opposing_team_observes(event_trigger(EventKind::AllyAction, None)));
    [180100] "PowerCompare" => resource::power_compare, setup_route(SetupStage::RoundStartCondition, 100, &[]);
    [180102] "PowerCompare" => resource::power_compare, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [180104] "PowerCompare" => resource::power_compare, setup_route(SetupStage::RoundStart, 1, &[]);
    [180106] "PowerCompare" => resource::power_compare, setup_route(SetupStage::CardSetup, 0, &[]);
    [89210] "ExpointMoreThan" => resource::ex_point_at_least, predicate(&[EventKind::ExPointChanged]);
    // 激情与谵妄 (10907) 426000141/426000241: the holder attacked at 5 moxie casts its speech once
    // (official 1143 R2); its own speech hitting our team is no trigger.
    [89209] "ExpointMoreThan" => resource::ex_point_at_least, after_shared_hit(event_target_observes(predicate(&[EventKind::TargetAttacked])));
    [89304] "ExpointMoreThan" => resource::ex_point_at_least, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    // 14-14 激情礼赞 119401101 `89301#5`: at round end, after the same skill's +1 moxie (301),
    // a full follower spends 5 and casts its ultimate inside that step (capture 2237 R2: -1, -4).
    [89301] "ExpointMoreThan" => resource::ex_point_at_least, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [1008101] "Synchronization" => resource::synchronization, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [526203, 526210] "ExpointLessThan" => resource::ex_point_at_most, predicate(&[EventKind::ExPointChanged]);
    // 岁月遗忘之地 (10903) 526000131: +10% damage for each of #4..#0 the main target's moxie is at most.
    [526201] "ExpointLessThan" => resource::ex_point_at_most, attack_only(event_trigger(EventKind::SkillEffectStarted, Some(SkillPhase::Immediate)));
    [544005] "NotInMagicCircleId" => magic_circle::absent, setup_route(SetupStage::EnterFight, 0, &[]);
    [544100 as ROUND_START_ELECTRIC_FIELD_ABSENCE_KEY] "NotInMagicCircleId" => magic_circle::absent, qualifies_driver(setup_route(SetupStage::RoundStartCondition, 100, &[EventKind::FieldChanged]), ROUND_INTERVAL_KEY);
    [544203] "NotInMagicCircleId" => magic_circle::absent, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [544402] "NotInMagicCircleId" => magic_circle::absent, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [542103, 542104] "InMagicCircleId" => magic_circle::present, setup_route(SetupStage::RoundStart, 1, &[EventKind::FieldChanged]);
    [542203, 542903] "InMagicCircleId" => magic_circle::present, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [542210] "InMagicCircleId" => magic_circle::present, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [542402] "InMagicCircleId" => magic_circle::present, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [542004 as FIELD_PRESENT_PREDICATE_KEY] "InMagicCircleId" => magic_circle::present, predicate(&[EventKind::FieldChanged]);
    // 05 = entering the fight, like 544005 NotInMagicCircleId (告死鸟's passive).
    [542005] "InMagicCircleId" => magic_circle::present, setup_route(SetupStage::EnterFight, 0, &[]);
    [542212] "InMagicCircleId" => magic_circle::active, strict_arguments(predicate(&[EventKind::AllyAction]));
    [542301] "InMagicCircleId" => magic_circle::present, reaction_targets_owner(event_trigger(EventKind::SmallRoundEnd, None));
    [542304] "InMagicCircleId" => magic_circle::present, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [711039] "AddMagicCircle" => magic_circle::added, reaction_targets_owner(opens_field_level_grant(timed_array_deployment(event_trigger(EventKind::FieldChanged, None))));
    [712040] "RemoveMagicCircle" => magic_circle::removed, event_trigger(EventKind::FieldChanged, None);
    [10 as BUFF_ID_ADD_KEY] "BuffIdAdd" => buff::buff_added, enemy_buff_family_self_grant(reactivates_on(event_trigger(EventKind::BuffChanged, None), &[EventKind::BuffAdded]));
    [88] "BuffTypeAdd" => buff::buff_type_added, event_trigger(EventKind::BuffAdded, None);
    [49] "BuffIdDel" => buff::buff_removed, event_trigger(EventKind::BuffRemoved, None);
    [515005] "BuffIdExpireOnly" => buff::buff_expired, reaction_targets_owner_on_side(in_event_sibling_frame(event_trigger(EventKind::BuffRemoved, None)));
    // Fires when the holder enters HP bar N (official 0056 20811: 222001543 right after 125).
    [510] "MultiHpXIn" => parse::multi_hp_segment, reaction_targets_owner(event_target_observes(event_trigger(EventKind::HpSegmentAdvanced, None)));
    [552017] "Random" => parse::random, predicate(&[]);
    [552203] "Random" => parse::random, predicate(&[]);
    [552212] "Random" => parse::random, predicate(&[]);
    [552210 as AFTER_HIT_RANDOM_KEY] "Random" => parse::random, predicate(&[]);
    [34201] "UseSkillEffectTag" => active_skill::effect_tags, uses_inherited_skill_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate)));
    [34208] "UseSkillEffectTag" => active_skill::strict_effect_tags, strict_arguments(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [34210] "UseSkillEffectTag" => active_skill::effect_tags, qualifies_driver(reaction_targets_causing_frame(cast_psychube(before_publish(event_trigger(EventKind::SkillAction, Some(SkillPhase::HitPassives))))), DefinitionKey::new(25210, "UseExSkill"));
    // 6-24 规则 1131009: 6202#1 + 10004#205#-300 cuts only rank-1 hits on the holder (official capture).
    [6202] "UseSkillStar" => active_skill::incoming_rank, incoming_attack_modifier(predicate(&[]));
    // Paired with 22209 BeAttacked: "受到2阶及以上的咒语攻击时" (12-11/12-22 防空避险 104332041/
    // 104332341 "22209&6209#2", "22209&6209#3"; 199 uses).
    [6209] "UseSkillStar" => active_skill::incoming_rank, predicate(&[EventKind::TargetAttacked]);
    [6210] "UseSkillStar" => active_skill::incantation_rank, reaction_targets_causing_frame(after_skill(before_publish(event_trigger(EventKind::SkillAction, Some(SkillPhase::HitPassives)))));
    [500203] "SkillType" => active_skill::skill_type, predicate(&[EventKind::SkillAction]);
    [500210] "SkillType" => active_skill::skill_type, predicate(&[EventKind::SkillAction]);
    [500212 as COMPLETED_ATTACK_TYPE_KEY] "SkillType" => active_skill::completed_attack_type, predicate(&[EventKind::AllyAction]);
    [34203] "UseSkillEffectTag" => active_skill::effect_tag, event_trigger(EventKind::SkillEffectStarted, Some(SkillPhase::Immediate));
    [34212] "UseSkillEffectTag" => active_skill::effect_tag, predicate(&[]);
    [551213] "BeAttackedByEffectTag" => active_skill::single_effect_tag, opposing_team_observes(event_trigger(EventKind::SkillAction, Some(SkillPhase::HitPassives)));
    [33201] "HurtRestraint" => parse::hurt_restrained, predicate(&[]);
    [33203] "HurtRestraint" => parse::hurt_restrained, predicate(&[]);
    [33204] "HurtRestraint" => parse::hurt_restrained, incoming_attack_modifier(attack_target_observes(event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate))));
    [33209] "HurtRestraint" => parse::hurt_restrained, attacked_skills(predicate(&[EventKind::TargetAttacked]));
    [47204] "HurtNotRestraint" => parse::hurt_not_restrained, incoming_attack_modifier(predicate(&[]));
    [47209] "HurtNotRestraint" => parse::hurt_not_restrained, after_shared_hit(predicate(&[EventKind::TargetAttacked]));
    [53201] "HurtNumType" => parse::damage_target_count_kind, predicate(&[]);
    [53203] "HurtNumType" => parse::damage_target_count_kind, predicate(&[]);
    // When attacked, by the attack's target kind (1 single, 2 multi): passive 2225 "受到的群体伤害
    // 降低25%，受到的单体伤害提升25%" (142 stages). Official 1618 (4-4): AoE hits on 奥利图欧 are
    // ours − 250 in the regular term (3150 vs 3918), single hits + 250 (24724 vs 20736); 露西's
    // 动能守恒, a nested 60053 cast on a death, gets the AoE − 250 too (20390 vs 25245).
    [53204] "HurtNumType" => parse::incoming_damage_target_count_kind, incoming_attack_modifier(event_trigger(EventKind::SkillAction, None));
    [53208] "HurtNumType" => parse::damage_target_count_kind, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [53209] "HurtNumType" => parse::received_damage_target_count_kind, received_target_count(predicate(&[EventKind::TargetAttacked]));
    [53210] "HurtNumType" => parse::damage_target_count_kind, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [53211] "HurtNumType" => parse::received_damage_target_count_kind, qualifies_driver(after_hit_observers(event_trigger(EventKind::TargetAttacked, None)), DefinitionKey::new(22211, "BeAttacked"));
    // 7-12 厄险 1194006: a reality attack grants 11940061 as it starts (official capture).
    [20202] "HurtReal" => parse::reality_damage, behavior_trigger(incoming_attack_modifier(attack_target_observes(predicate(&[]))), DefinitionKey::new(1, "AddBuff"), EventKind::SkillAction, SkillPhase::Immediate);
    [20204] "HurtReal" => parse::incoming_reality_damage, behavior_trigger(incoming_attack_modifier(attack_target_observes(predicate(&[]))), DefinitionKey::new(1, "AddBuff"), EventKind::SkillAction, SkillPhase::Immediate);
    // "受到现实/精神创伤时": only the unit that was hit reacts. 5-20's boss forms gained moxie
    // from their own ultimate's hits (1143003 / 1143004, +1 per hero hit) where official
    // 1109 R13 and 0523 R8 show none.
    [20209] "HurtReal" => parse::reality_damage, after_shared_hit(event_target_observes(predicate(&[EventKind::TargetAttacked])));
    // 7-12 黑豆壳 (1194004): −30% and one 豆类过敏 on the mental attacker (official 1715 R3).
    [21204] "HurtMagic" => parse::incoming_mental_damage, behavior_trigger(incoming_attack_modifier(attack_target_observes(predicate(&[]))), DefinitionKey::new(1, "AddBuff"), EventKind::SkillAction, SkillPhase::Immediate);
    // 一路平安 (11006) 3180490: the mental half of 20202 (crit defense -15% against mental hits).
    [21202] "HurtMagic" => parse::mental_damage, behavior_trigger(incoming_attack_modifier(attack_target_observes(predicate(&[]))), DefinitionKey::new(1, "AddBuff"), EventKind::SkillAction, SkillPhase::Immediate);
    [21209] "HurtMagic" => parse::mental_damage, after_shared_hit(event_target_observes(predicate(&[EventKind::TargetAttacked])));
    [538203] "EntityHurtMagic" => parse::mental_damage, predicate(&[]);
    [540203] "EntityHurtReal" => parse::reality_damage, predicate(&[]);
    [58201] "PerExPoint" => resource::per_ex_point, reads_action_start(predicate(&[]));
    // 9-1 再生Ⅰ (2355): one 3173114 layer per moxie at round start (official 1705: 2 moxie → layer 2).
    [58101] "PerExPoint" => resource::per_ex_point, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    [765203] "PerAura" => resource::per_eureka, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [1] "LifeLess" => parse::hp_less, reaction_targets_owner(predicate(&[EventKind::HpLost]));
    [1201] "LifeLess" => parse::hp_less, predicate(&[]);
    [1101] "LifeLess" => parse::hp_less_permille, setup_route(SetupStage::RoundStartCondition, 101, &[]);
    // 12-22 隆冬的盗作 战略布局 104332242 summons a 塔强卡 at its round start below 75/50/25%.
    [1102] "LifeLess" => parse::hp_less, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [1103] "LifeLess" => parse::hp_less, setup_route(SetupStage::RoundStart, 1, &[]);
    [1104] "LifeLess" => parse::hp_less, shares_limit_with_equal_threshold(setup_route(SetupStage::RoundStartLate, 0, &[]));
    [1105] "LifeLess" => parse::hp_less, setup_route(SetupStage::AfterRoundStart, 0, &[]);
    [1203] "LifeLess" => parse::hp_less, predicate(&[]);
    // 14-19 兰斯洛特's own attacks: 饮血长剑 119401123 `1208#500` adds Origin damage and 誓以诺言
    // 119401126 `1208#300` recasts 拒不退却 when its HP is below the permille as it casts
    // (paper rule; capture 2240 never dropped it under 80%).
    [1208] "LifeLess" => parse::hp_less, predicate(&[]);
    [1204] "LifeLess" => parse::hp_less, incoming_attack_modifier(predicate(&[]));
    // 2-14 2539 祈祷降临 `1301#400` ("当回合结束时，若生命低于40%"): official 2240 casts its ritual in
    // the owner's round end after its actions, the lane 45304 uses (round 2, /12).
    [1301] "LifeLess" => parse::hp_less, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    // 1304 = LifeLess checked at 304 (after the round's settlement), the pair of 2304 LifeMore.
    // 5-20 boss 151414's 奏乐礼 1143002 (`1304#500` → 50010#1#1): official 0523 adds its one extra
    // attack after the boss's own two actions, once in each round it ends below half (R10 and R11),
    // not once per hit taken. 120390200 lists 1209|1104|1304 as its three timings.
    [1304] "LifeLess" => parse::hp_less, shares_limit_with_equal_threshold(reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None)));
    [1209] "LifeLess" => parse::hp_less, shares_limit_with_equal_threshold(event_target_observes(hp_thresholds(once_per_action(predicate(&[EventKind::HpLost])))));
    [2104] "LifeMore" => parse::hp_more, setup_route(SetupStage::RoundStartLate, 0, &[]);
    [2203] "LifeMore" => parse::hp_more, predicate(&[]);
    // SS-01 压制Ⅲ 2203: 2204#800 cuts hits on the holder by 25% while above 80% hp (official capture).
    [2204] "LifeMore" => parse::hp_more_threshold, incoming_attack_modifier(predicate(&[]));
    [2210] "LifeMore" => hp::more_than_permille, attack_only(phased_predicate(&[EventKind::SkillAction], SkillPhase::AfterDamage));
    [2301] "LifeMore" => parse::hp_more, event_trigger(EventKind::SmallRoundEnd, None);
    [2304] "LifeMore" => parse::hp_more, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    // Timing 302 is RoundEnd for every other condition type (18302, 19302, 51302, 57302, ...).
    // 2-8 溶解再生 2305: "2302#500" lose 20% current HP / "1302#500" heal 10% lost HP at round
    // end (official 1204: the >50% loss lands every round the stage enemy is above half).
    [2302] "LifeMore" => parse::hp_more, event_trigger(EventKind::RoundEnd, None);
    [1302] "LifeLess" => parse::hp_less, event_trigger(EventKind::RoundEnd, None);
    [744203] "PerHp" => hp::per_hp, predicate(&[EventKind::HpLost]);
    [72203] "LifePerGapTimes" => hp::per_gap_times, predicate(&[EventKind::HpLost]);
    [72204] "LifePerGapTimes" => hp::per_gap_times, incoming_attack_modifier(predicate(&[EventKind::HpLost]));
    [12203] "LostLifePer" => hp::per_lost_hp, predicate(&[EventKind::HpLost]);
    // 2202 顽固 `12204#100` → `10004#205#-50` ("每损失10%的生命，受到伤害降低5%"): official H1-11 capture
    // 0041 takes 5% off per full 10% the holder had lost before the hit (88% → 1 step, 79% → 2,
    // 68% → 3, 58% → 4).
    [12204] "LostLifePer" => hp::per_lost_hp, incoming_attack_modifier(predicate(&[EventKind::HpLost]));
    [623203] "HpLostRatio" => hp::per_lost_hp, predicate(&[EventKind::HpLost]);
    [623204] "HpLostRatio" => hp::per_lost_hp, incoming_attack_modifier(predicate(&[EventKind::HpLost]));
    // 10-6 冰原掩蔽 (3180490): every non-critical hit on the dog, reality or mental, gives the
    // attacker one 覆雪 3180001; critical hits give none (official 1703 / 1728).
    [29209] "NoCrit" => parse::no_crit, after_shared_hit(event_target_observes(predicate(&[EventKind::TargetAttacked])));
    [30208] "AttackCrit" => parse::attack_crit, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [30402] "AttackCrit" => parse::attack_crit, initial_critical_follow_up(event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage)));
    [30210] "AttackCrit" => parse::attack_crit, phased_predicate(&[EventKind::SkillAction], SkillPhase::AfterHit);
    [572212] "PerTeamEntityCritical" => parse::per_team_entity_critical, reaction_targets_causing_frame(team_observes(event_trigger(EventKind::AllyAction, None)));
    [7203] "BeforeCrit" => parse::before_crit, event_trigger(EventKind::SkillAction, Some(SkillPhase::Damage));
    [740203] "BloodPoolMax" => resource::blood_pool_max, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [751101] "ExSkillLevel" => target_identity::ex_skill_level, predicate(&[]);
    [751104] "ExSkillLevel" => target_identity::ex_skill_level, setup_route(SetupStage::RoundStartLate, 0, &[]);
    [751210] "ExSkillLevel" => target_identity::ex_skill_levels, predicate(&[]);
    [718212] "ActOrderRange" => act_order::range, event_trigger(EventKind::AllyAction, None);
    [35201] "ActOrder" => act_order::order, event_trigger(EventKind::SkillAction, None);
    [35203] "ActOrder" => act_order::order, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [35208] "ActOrder" => act_order::order, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [35210] "ActOrder" => act_order::order, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    // Tower (迷思海) battles, 12-19: routes not seen in a capture, filled from the dominant route of
    // each three-digit trigger suffix and the usual parser of the condition (battle_check READY).
    [535102] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [54301] "ZeroHurt" => resource::zero_hurt, event_trigger(EventKind::SmallRoundEnd, None);
    [85204] "PerBuffTypeCountGroupByTypeId" => buff::status_category_type_count, incoming_attack_modifier(predicate(&[]));
    [1213] "LifeLess" => parse::hp_less, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::HitPassives)));
    [34213] "UseSkillEffectTag" => active_skill::effect_tags, filters_behavior_targets(event_trigger(EventKind::SkillAction, Some(SkillPhase::HitPassives)));
    [513210] "SelfTeamHasBuffTypeLayerMoreThan" => buff::team_buff_type_layer_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [61204] "PerBuffIdCount" => buff::per_buff_id_count, incoming_attack_modifier(predicate(&[]));
    [6204] "UseSkillStar" => active_skill::incoming_rank, incoming_attack_modifier(predicate(&[]));
    [82102] "HasTypeIdBuffLessThan" => buff::buff_type_at_most, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [1210] "LifeLess" => parse::hp_less, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [180212] "PowerCompare" => resource::power_compare, event_trigger(EventKind::AllyAction, None);
    [180214] "PowerCompare" => resource::power_compare, reaction_targets_causing_frame(event_trigger(EventKind::ShellDeployed, None));
    [180215] "PowerCompare" => resource::power_compare, reaction_targets_causing_frame(event_trigger(EventKind::ShellRetrieved, None));
    [180304] "PowerCompare" => resource::power_compare, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [18211] "HasBuff" => buff::primary_status_present, released_target_hit(event_trigger(EventKind::TargetAttacked, None));
    [19202] "HasBuffId" => buff::buff_present, behavior_trigger(incoming_attack_modifier(attack_target_observes(predicate(&[]))), DefinitionKey::new(1, "AddBuff"), EventKind::SkillAction, SkillPhase::Immediate);
    [2208] "LifeMore" => parse::hp_more, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [30209] "AttackCrit" => parse::attack_crit, after_shared_hit(event_target_observes(predicate(&[EventKind::TargetAttacked])));
    [3201] "LifeMoreThanTarget" => hp::life_more_than_target, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [4203] "LifeLessThanTarget" => hp::life_less_than_target, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [500211] "SkillType" => active_skill::skill_type, released_target_hit(event_trigger(EventKind::TargetAttacked, None));
    [501204] "UseHurtSkill" => active_skill::hurt_skill, incoming_attack_modifier(predicate(&[]));
    [510304] "MultiHpXIn" => parse::multi_hp_segment, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [511301] "HasTypeBuffIdsMoreThan" => buff::buff_status_at_least, event_trigger(EventKind::SmallRoundEnd, None);
    [512201] "HasTypeBuffIdsLessThan" => buff::buff_status_at_most, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [51304] "HasTypeIdBuffMoreThan" => buff::buff_type_at_least, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [513100] "SelfTeamHasBuffTypeLayerMoreThan" => buff::team_buff_type_layer_at_least, setup_route(SetupStage::RoundStartCondition, 100, &[]);
    [513104] "SelfTeamHasBuffTypeLayerMoreThan" => buff::team_buff_type_layer_at_least, setup_route(SetupStage::RoundStartLate, 0, &[]);
    [513209] "SelfTeamHasBuffTypeLayerMoreThan" => buff::team_buff_type_layer_at_least, after_shared_hit(event_target_observes(predicate(&[EventKind::TargetAttacked])));
    [513301] "SelfTeamHasBuffTypeLayerMoreThan" => buff::team_buff_type_layer_at_least, event_trigger(EventKind::SmallRoundEnd, None);
    [514102] "SelfTeamHasBuffTypeLayerLessThan" => buff::team_buff_type_layer_at_most, setup_route(SetupStage::RoundStartCondition, 102, &[]);
    [514210] "SelfTeamHasBuffTypeLayerLessThan" => buff::team_buff_type_layer_at_most, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterHit));
    [526104] "ExpointLessThan" => resource::ex_point_at_most, setup_route(SetupStage::RoundStartLate, 0, &[]);
    [535301] "TypeIdBuffCountMoreThan" => buff::buff_type_at_least, event_trigger(EventKind::SmallRoundEnd, None);
    [552104] "Random" => parse::random, setup_route(SetupStage::RoundStartLate, 0, &[]);
    [552301] "Random" => parse::random, event_trigger(EventKind::SmallRoundEnd, None);
    [552304] "Random" => parse::random, reaction_targets_owner(event_trigger(EventKind::RoundEndAfterSettlement, None));
    [56203] "NoBuff" => buff::status_absent, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [57203] "NoBuffId" => buff::buff_absent, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [573208] "PerTeamOtherEntityDmgType" => entity_count::other_ally_damage_type, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [58203] "PerExPoint" => resource::per_ex_point, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [6203] "UseSkillStar" => active_skill::incoming_rank, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [6208] "UseSkillStar" => active_skill::incoming_rank, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [66204] "UseSpecificSkill" => active_skill::specific_skill, incoming_attack_modifier(predicate(&[]));
    [73201] "TeammateAliveNum" => entity_count::teammates_equal, event_trigger(EventKind::SkillAction, Some(SkillPhase::Immediate));
    [74208] "MonsterAliveNumMoreThan" => entity_count::alive_allied_model_at_least, event_trigger(EventKind::SkillAction, Some(SkillPhase::AfterDamage));
    [82301] "HasTypeIdBuffLessThan" => buff::buff_type_at_most, event_trigger(EventKind::SmallRoundEnd, None);
    [85209] "PerBuffTypeCountGroupByTypeId" => buff::status_category_type_count, after_shared_hit(event_target_observes(predicate(&[EventKind::TargetAttacked])));
    [89302] "ExpointMoreThan" => resource::ex_point_at_least, event_trigger(EventKind::RoundEnd, None);
}

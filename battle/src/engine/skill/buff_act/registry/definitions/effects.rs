use sonettobuf::effect_type_enum::EffectType;

use super::super::*;
use crate::engine::skill::buff_act;

buff_act_definitions! {
    (100, "Attr") => Attr,
        transactions: [EventKind::BuffAdded, EventKind::BuffChanged, EventKind::BuffRemoved],
        transaction_wire_markers: [EventKind::BuffChanged],
        publications: [
            EventKind::BuffAdded => BeforePublish
        ],
        frame: CausingFrame,
        transaction: buff_act::attr::transaction_rule_ops,
        replacement_publication: BeforePublish,
        wire: (buff_act::wire::BuffActWireDefinition::add_refresh(DefinitionKey::new(100, "Attr"), &[EffectType::Attr as i32]).with_attr_max_hp());
    (101, "EquipAttr") => EquipAttr,
        effect_time_subscription: false,
        supports: buff_act::equip_attr::supports,
        state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add_refresh(DefinitionKey::new(101, "EquipAttr"), &[EffectType::Attr as i32]));
    (108, "Attr") => UltimateAttribute,
        effect_time_subscription: false,
        supports: buff_act::ultimate_attribute::supports,
        state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add_refresh(DefinitionKey::new(108, "Attr"), &[EffectType::Attr as i32]));
    (111, "Attr") => AttrOnlyCalDamageBasicAttacked,
        effect_time_subscription: false,
        supports: buff_act::attr_only_cal_damage_attack::supports_basic_attacked,
        state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add_refresh(DefinitionKey::new(111, "Attr"), &[EffectType::Attr as i32]));
    (10021, "Rouge2AttrToRole") => Rouge2AttrToRole,
        transactions: [EventKind::BuffAdded, EventKind::BuffChanged, EventKind::BuffRemoved],
        publication: BeforePublish, frame: CausingFrame,
        transaction: buff_act::rouge2_attr_to_role::transaction_rule_ops,
        supports: buff_act::rouge2_attr_to_role::supports,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(10021, "Rouge2AttrToRole"), &[EffectType::None as i32]).with_max_hp(1, 0));
    (10023, "Rouge2AttrToExRole") => Rouge2RelicMight,
        effect_time_subscription: false,
        supports: buff_act::rouge2_relic_might::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(10023, "Rouge2AttrToExRole"), &[EffectType::None as i32])
            .with_untagged_grant_marker());
    (1058, "Rouge2RevivalCoin") => Rouge2RevivalCoin,
        effect_time_subscription: false, supports: |args| args.is_empty(), effect_route: (12, 0),
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1058, "Rouge2RevivalCoin"), &[EffectType::None as i32])
            .with_untagged_grant_marker());
    (853 as ATTR_BY_LOST_HP_KEY, "AttrByLostHp") => AttrByLostHp, effect_time_subscription: false,
        supports: buff_act::attr_by_lost_hp::supports, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(ATTR_BY_LOST_HP_KEY, &[EffectType::None as i32]));
    (1056, "AttrByLostHp") => AttrByLostHp, effect_time_subscription: false,
        supports: buff_act::attr_by_lost_hp::supports, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1056, "AttrByLostHp"), &[EffectType::None as i32]));
    (201 as PERIODIC_CURE_KEY, "Cure") => Cure,
        opening_round_start: OpeningRoundStart::LaterRoundsOnly,
        recurring_round_start: RecurringRoundStart::OutsideRoundStartFrame,
        runtime: |context| buff_act::cure::round_start(context.managers, context.subscriber, context.event?),
        supports: |args| buff_act::cure::supports(BuffActKind::Cure, args), wire: (buff_act::wire::BuffActWireDefinition::all(PERIODIC_CURE_KEY, &[EffectType::Cure as i32]));
    (202, "Dot") => Dot, stat_read: ByArguments,
        runtime: |context| Some(buff_act::damage_over_time::round_end_dot_rule_ops(context.managers, context.pool, context.determinism, context.subscriber)),
        supports: buff_act::damage_over_time::supports_round_end_dot, wire: (buff_act::wire::BuffActWireDefinition::add_refresh(DefinitionKey::new(202, "Dot"), &[EffectType::Dot as i32]));
    (203, "Dot") => Dot, stat_read: ByArguments,
        runtime: |context| Some(buff_act::damage_over_time::shielded_dot_rule_ops(context.managers, context.pool, context.determinism, context.subscriber)),
        supports: buff_act::damage_over_time::supports_dot, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(203, "Dot"), &[EffectType::Dot as i32]));
    (925, "BuffAddActAndHurt") => BuffAddActAndHurt, source: Applier, stat_read: ByArguments,
        runtime: |context| Some(buff_act::damage_over_time::action_hurt_rule_ops(context.managers, context.pool, context.determinism, context.subscriber, context.event?)),
        supports: buff_act::damage_over_time::supports_action_hurt, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(925, "BuffAddActAndHurt"), &[EffectType::Buffaddact as i32]));
    (213, "Dot") => Dot, stat_read: ByArguments,
        runtime: |context| Some(buff_act::damage_over_time::layered_damage_rule_ops(context.managers, context.pool, context.determinism, context.subscriber)),
        supports: buff_act::damage_over_time::supports_dot, wire: (buff_act::wire::BuffActWireDefinition::new(DefinitionKey::new(213, "Dot"), &[], &[EffectType::Dot as i32], &[]));
    // 12-5 甲壳质 6240522 `512#1#99#150`: official 1711 R7 writes a CURE marker (the buff id) and a
    // plain 3745 heal, both under buffActId 512, inside the killing hit's step.
    (512, "Cure") => Cure,
        runtime_marker: BeforeChanges(Owner),
        runtime: |context| buff_act::revive::rule_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::revive::supports, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(512, "Cure"), &[EffectType::Cure as i32]));
    // 7-7 纯真气球 11940012 `718#1#99#300` ("被攻击后回复30%已损失生命"): official 2310 R2 heals
    // 2348 right after a 7829 hit, behind a CURE marker (all 7 rows are `718#1#99#N`).
    (718, "CureBeAttacked") => CureBeAttacked, events: [EventKind::BeAttacked], source: Owner,
        runtime_marker: BeforeChanges(Owner),
        runtime: |context| buff_act::cure::after_attacked(context.managers, context.subscriber, context.event?),
        supports: buff_act::cure::supports_lost_hp, wire: (buff_act::wire::BuffActWireDefinition::new(DefinitionKey::new(718, "CureBeAttacked"), &[], &[EffectType::Cure as i32], &[]));
    (849, "AdvancedCure") => AdvancedCure, events: [EventKind::BeAttacked],
        owns_duration: |_| true,
        runtime_marker: BeforeChanges(Owner),
        runtime: |context| buff_act::cure::advanced(context.managers, context.subscriber, context.event?),
        supports: |args| buff_act::cure::supports(BuffActKind::AdvancedCure, args), wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(849, "AdvancedCure"), &[EffectType::None as i32]));
    (113, "AttrOnlyCalDamageAttack") => AttrOnlyCalDamageAttack,
        supports: |args| matches!(args, [_, _, consume, ..] if *consume != 0), state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(113, "AttrOnlyCalDamageAttack"), &[EffectType::None as i32]));
    (1001, "AttrOnlyCalDamageAttackBigSkill") => AttrOnlyCalDamageAttackBigSkill,
        effect_time_subscription: false,
        supports: |args| matches!(args, [_, _, consume, ..] if *consume != 0), state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1001, "AttrOnlyCalDamageAttackBigSkill"), &[EffectType::None as i32]));
    (112, "AttrOnlyCalDamageBeAttacked") => AttrOnlyCalDamageBeAttacked,
        effect_time_subscription: false,
        supports: buff_act::attr_only_cal_damage_attack::supports_be_attacked, state_consumer: true,
        defeating_hit_charge: buff_act::attr_only_cal_damage_attack::consume_rule_op, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(112, "AttrOnlyCalDamageBeAttacked"), &[EffectType::None as i32]));
    (114, "AttrOnlyCalDamageBeAttackedType") => AttrOnlyCalDamageBeAttackedType,
        effect_time_subscription: false,
        supports: buff_act::attr_only_cal_damage_attack::supports_be_attacked_type, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(114, "AttrOnlyCalDamageBeAttackedType"), &[EffectType::None as i32]));
    (740, "AttrOnlyCalDamageInExtra") => AttrOnlyCalDamageInExtra,
        effect_time_subscription: false,
        supports: buff_act::attr_only_cal_damage_attack::supports_extra_action, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add_refresh(DefinitionKey::new(740, "AttrOnlyCalDamageInExtra"), &[EffectType::None as i32]));
    // 10-6 狂吠's 伤口暴露 110050101 `104#206#-200`: −20% 受创减免 against reality hits only
    // (official 1703: 狂吠 1080 on 纸信圈儿 with it; 疾驰 1301 vs a mental-only 1106 without it).
    (104, "AttrReal") => AttrReal,
        effect_time_subscription: false,
        supports: buff_act::attr_only_cal_damage_attack::supports_attr_real,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(104, "AttrReal"), &[EffectType::Attr as i32]));
    // 3-15's machines: 3113 绝对现实防御 `104#206#1000` and 3123 绝对精神防御 `105#206#1000` on the
    // boss; every official add of a 104/105 buff (21 in 0034 and 1003) is followed by ATTR.
    (105, "AttrMagic") => AttrMagic,
        effect_time_subscription: false,
        supports: buff_act::attr_only_cal_damage_attack::supports_attr_real,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(105, "AttrMagic"), &[EffectType::Attr as i32]));
    (106, "AttrSkillSingle") => AttrSkillSingle, effect_time_subscription: false,
        supports: buff_act::attr_by_skill_target_count::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(106, "AttrSkillSingle"), &[EffectType::None as i32]));
    (107, "AttrSkillMultiple") => AttrSkillMultiple, effect_time_subscription: false,
        supports: buff_act::attr_by_skill_target_count::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(107, "AttrSkillMultiple"), &[EffectType::None as i32]));
    (724, "CreateTempCard") => CreateTempCard,
        source: Owner, scoped_runtime: buff_act::create_temp_card::rule_ops,
        supports: buff_act::create_temp_card::supports, references: references_for_feature,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(724, "CreateTempCard"), &[EffectType::None as i32]));
    (947, "AddSelfSkill3Card") => AddSelfSkill3Card, source: Owner,
        runtime: |context| buff_act::cold_saturday::add_self_skill3_card_ops(context.managers, context.subscriber, context.event),
        supports: buff_act::cold_saturday::supports_add_self_skill3_card,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(947, "AddSelfSkill3Card"), &[EffectType::None as i32]));
    (948, "ColdSaturdayHurt") => ColdSaturdayHurt, events: [EventKind::EntityDied], source: Applier,
        scoped_runtime: |context| buff_act::cold_saturday::cold_saturday_hurt_scoped_ops(context.managers, context.pool, context.determinism, context.subscriber, context.event),
        supports: buff_act::cold_saturday::supports_cold_saturday_hurt,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(948, "ColdSaturdayHurt"), &[EffectType::None as i32]));
    (949, "ColdSaturdayPro") => ColdSaturdayPro, effect_time_subscription: false,
        supports: buff_act::cold_saturday::supports_cold_saturday_pro, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(949, "ColdSaturdayPro"), &[EffectType::None as i32]));
    (950, "ConsumeBuffAddSelfSkill3Card") => ConsumeBuffAddSelfSkill3Card, source: Owner,
        runtime: |context| buff_act::cold_saturday::consume_buff_add_self_skill3_card_ops(context.managers, context.subscriber, context.event),
        supports: buff_act::cold_saturday::supports_consume_buff_add_self_skill3_card,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(950, "ConsumeBuffAddSelfSkill3Card"), &[EffectType::None as i32]));
    (755, "AddCardByNoCard") => AddCardByNoCard,
        source: Owner, scoped_runtime: buff_act::add_card_by_no_card::rule_ops,
        supports: buff_act::add_card_by_no_card::supports, references: references_for_feature,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(755, "AddCardByNoCard"), &[EffectType::None as i32]));
    (739, "CreateHeroTempCards") => CreateHeroTempCards,
        scoped_runtime: |context| buff_act::add_sp_temp_card::hero_skill_subscriber_rule_ops(context.managers, context.pool, context.subscriber, context.event?),
        supports: buff_act::add_sp_temp_card::supports_hero_skill,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(739, "CreateHeroTempCards"), &[EffectType::None as i32]));
    (10015, "CreateTempSkill3Card") => CreateTempSkill3Card,
        scoped_runtime: |context| buff_act::add_sp_temp_card::configured_skill3_subscriber_rule_ops(
            context.subscriber,
            context.event?,
            context.pool.entity(context.subscriber.owner_uid)?.model_id,
        ),
        supports: buff_act::add_sp_temp_card::supports_configured_skill3,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(10015, "CreateTempSkill3Card"), &[EffectType::None as i32]));
    (302, "BeatBack") => BeatBack,
        event: EventKind::SkillAction, phase: HitPassives, source: Owner, actor: OpposingTeam, timing: AfterAction,
        runtime: |context| buff_act::riposte::holder_rule_ops(context.pool, context.subscriber, context.event?),
        supports: buff_act::riposte::supports_holder, references: references_for_feature, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(302, "BeatBack"), &[EffectType::Beatback as i32]));
    // Same `0#skill` form as 302. 7-12 厄险's hidden 11940061 (official 2026-12-14 capture)
    // counters a reality attacker with 捍卫之盾 inside the attacker's action, after its hits.
    (308, "BeatBack") => BeatBack,
        event: EventKind::SkillAction, phase: HitPassives, source: Owner, actor: OpposingTeam, timing: AttackedSkills,
        runtime: |context| buff_act::riposte::spent_holder_rule_ops(context.pool, context.subscriber, context.event?),
        supports: buff_act::riposte::supports_holder, references: references_for_feature, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(308, "BeatBack"), &[EffectType::Beatback as i32]));
    (301, "Taunt") => Taunt, effect_time_subscription: false, supports: |_| true, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(301, "Taunt"), &[EffectType::Taunt as i32]));
    // 【混乱】 "咒语有概率会选择错误的目标" (all five 848 buffs are `848#0`). The holder's
    // spells are redrawn at play time (runtime/schedule/player/card_ops.rs); officially the add
    // is followed by a CONFUSION marker on the holder (13-7, captures 1651 and 2200).
    (848, "Confusion") => Confusion, effect_time_subscription: false, supports: |_| true, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(848, "Confusion"), &[EffectType::Confusion as i32]));
    (303, "Rebound") => Rebound, source: Applier,
        timing_override: buff_act::rebound::timing,
        multiplicity: OncePerActionTarget,
        runtime: |context| buff_act::rebound::rule_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::rebound::supports, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(303, "Rebound"), &[EffectType::Rebound as i32]));
    (305, "AddToAttacker") => AddToAttacker,
        runtime_marker: BeforeChanges(EventSource),
        scoped_runtime: |context| buff_act::add_to_target::scoped_rule_ops(context.managers, context.subscriber, context.event?, context.catalog, context.pool, buff_act::add_to_target::RecipientScope::Action),
        supports: |args| matches!(args, [buff_id] if *buff_id > 0),
        wire: (buff_act::wire::BuffActWireDefinition::new(DefinitionKey::new(305, "AddToAttacker"), &[], &[EffectType::Addtoattacker as i32], &[]));
    (306, "ExPointFix") => ExPointFix, event: EventKind::BeAttacked,
        runtime: |context| buff_act::ex_point_fix::rule_ops(context.subscriber, context.event?),
        supports: buff_act::ex_point_fix::supports_holder,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(306, "ExPointFix"), &[])
            .without_initial_state_marker());
    (307, "ExPointFix") => ExPointFix, event: EventKind::BeAttacked,
        runtime: |context| buff_act::ex_point_fix::rule_ops(context.subscriber, context.event?),
        supports: buff_act::ex_point_fix::supports_attacker,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(307, "ExPointFix"), &[])
            .without_initial_state_marker());
    (401, "Dizzy") => Dizzy, effect_time_subscription: false,
        supports: |args| args.is_empty(), state_consumer: true, card_block: Every, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(401, "Dizzy"), &[EffectType::Dizzy as i32]));
    // 天使娜娜's 魅惑: the holder cannot act (its attack transfer is the buff's 835 feature).
    (842, "Charm") => Charm, effect_time_subscription: false,
        supports: |args| args.is_empty(), state_consumer: true, card_block: Every, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(842, "Charm"), &[EffectType::Charm as i32]));
    (710, "Freeze") => Freeze, effect_time_subscription: false,
        supports: |args| args.is_empty(), state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(710, "Freeze"), &[EffectType::Freeze as i32]));
    (706, "PassiveSkillInvalid") => PassiveSkillInvalid, effect_time_subscription: false,
        supports: |args| args.is_empty(), state_consumer: true, blocks_passive_rules: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(706, "PassiveSkillInvalid"), &[EffectType::Passiveskillinvalid as i32]));
    (402, "Petrified") => Petrified, event: EventKind::TargetAttacked, frame: CausingFrame,
        runtime: |context| buff_act::petrified::rule_ops(context.managers, context.catalog, context.subscriber, context.event?),
        supports: |args| args.is_empty(), state_consumer: true, card_block: Every,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(402, "Petrified"), &[]));
    (855, "RetainPetrified") => RetainPetrified, effect_time_subscription: false,
        supports: |args| args.is_empty(), state_consumer: true, effect_route: (0, 0),
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(855, "RetainPetrified"), &[EffectType::Retainpertrified as i32])
            .with_untagged_grant_marker());
    (403, "Sleep") => Sleep, event: EventKind::TargetAttacked, frame: CausingFrame,
        runtime: |context| buff_act::sleep::rule_ops(context.subscriber, context.event?),
        supports: |args| args.is_empty(), card_block: Every, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(403, "Sleep"), &[EffectType::Sleep as i32]));
    (404, "Frozen") => Frozen, event: EventKind::TargetAttacked, frame: CausingFrame,
        runtime: |context| buff_act::frozen::rule_ops(context.catalog, context.subscriber, context.event?),
        supports: |args| args.is_empty(), state_consumer: true, card_block: Every,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(404, "Frozen"), &[EffectType::Frozen as i32]));
    (501, "Shield") => Shield, effect_time_subscription: false,
        supports: buff_act::shield::supports, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(501, "Shield"), &[EffectType::Shield as i32]));
    (511, "FixedHurt") => FixedHurt, effect_time_subscription: false,
        supports: buff_act::fixed_hurt::supports, state_consumer: true, timed_apply_uid_reservations: 1, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(511, "FixedHurt"), &[EffectType::Fixedhurt as i32]));
    (610, "FixedDamage") => FixedDamage, effect_time_subscription: false,
        events: [EventKind::AllyAction, EventKind::SkillAction],
        scoped_runtime: |context| buff_act::fixed_damage::expiry_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::fixed_damage::supports, state_consumer: true,
        carrier_support: buff_act::fixed_damage::supports_carrier,
        completion_gap: "only counted Version 7 single-target primary skill hits are captured; uncounted and secondary damage routes remain unverified",
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(610, "FixedDamage"), &[EffectType::Fixeddamage as i32])
            .with_untagged_grant_marker());
    (503, "AddToTarget") => AddToTarget,
        publications: [
            EventKind::SkillCast => BeforePublish
        ],
        scoped_runtime: buff_act::bullet::add_to_target,
        supports: |_| true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(503, "AddToTarget"), &[EffectType::Addtotarget as i32]));
    (505, "DodgeSpecSkill") => DodgeSpecSkill, effect_time_subscription: false,
        events: [EventKind::AllyAction],
        scoped_runtime: |context| buff_act::dodge_spec_skill::rule_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::dodge_spec_skill::supports_skill_slots, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(505, "DodgeSpecSkill"), &[EffectType::Dodgespecskill as i32]));
    (507, "DodgeSpecSkill2") => DodgeDamageType, effect_time_subscription: false,
        events: [EventKind::AllyAction, EventKind::BuffFeatureTriggered],
        scoped_runtime: |context| buff_act::dodge_spec_skill::rule_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::dodge_spec_skill::supports_damage_types, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(507, "DodgeSpecSkill2"), &[EffectType::Dodgespecskill2 as i32]));
    (510, "DamageNotMoreThan") => DamageNotMoreThan, effect_time_subscription: false,
        events: [EventKind::TargetAttacked],
        runtime: |context| buff_act::damage_not_more_than::consume_after_hit(context.managers, context.subscriber, context.event?),
        supports: buff_act::damage_not_more_than::supports, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(510, "DamageNotMoreThan"), &[EffectType::Damagenotmorethan as i32]));
    (509, "ImmunityExpointChange") => MoxieReductionImmunity,
        effect_time_subscription: false, supports: |args| args.is_empty(), state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(509, "ImmunityExpointChange"), &[EffectType::None as i32]));
    (518, "AddToTarget") => AddToTarget,
        scoped_runtime: |context| buff_act::add_to_target::scoped_rule_ops(context.managers, context.subscriber, context.event?, context.catalog, context.pool, buff_act::add_to_target::RecipientScope::Action),
        supports: |_| true;
    (519, "RealHurtFix") => RealHurtFix, effect_time_subscription: false,
        supports: |args| matches!(args, [value] if *value != 0), state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add_refresh(DefinitionKey::new(519, "RealHurtFix"), &[EffectType::Realhurtfix as i32]));
    (520, "RealHarmFix") => RealHarmFix, effect_time_subscription: false,
        supports: |args| matches!(args, [value] if *value != 0), state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add_refresh(DefinitionKey::new(520, "RealHarmFix"), &[EffectType::Realharmfix as i32]));
    (522, "RealHarmSkillEffectFix") => RealHarmSkillEffectFix, effect_time_subscription: false, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(522, "RealHarmSkillEffectFix"), &[EffectType::Realharmskilleffectfix as i32]));
    // "不优先被选为次要目标" (522001141); 4-13's mechanism units carry it in 22201 (502|511#1|601#10000|705).
    // Officially the add shows a SELECTLAST marker after FIXEDHURT and INJURY (capture 0021).
    (705, "SelectLast") => SelectLast, effect_time_subscription: false,
        supports: |args| args.is_empty(), state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(705, "SelectLast"), &[EffectType::Selectlast as i32]));
    (1179, "RealHurtRateByOriginDmg") => RealHurtRateByOriginDmg, effect_time_subscription: false,
        supports: |args| matches!(args, [rate] if *rate > 0), state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1179, "RealHurtRateByOriginDmg"), &[EffectType::None as i32]));
    (601, "Injury") => Injury, effect_time_subscription: false,
        supports: |args| matches!(args, [value] if *value != 0), state_consumer: true, healing_taken: buff_act::registry::HealingTaken::Sum(buff_act::injury::healing_taken),
        wire: (buff_act::wire::BuffActWireDefinition::add_refresh(DefinitionKey::new(601, "Injury"), &[EffectType::Injury as i32]));
}

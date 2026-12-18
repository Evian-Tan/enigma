use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{DamageFormulaInput, calculate_genesis, modifiers},
    entity::attr::AttrId,
    event::payload::{BattleEvent, HitEvent},
    manager::{
        BattleManagers,
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub(super) fn accepts_defeating_hit(hit: &HitEvent) -> bool {
    hit.damage_from == HurtDamageFromType::Skill
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    let BattleEvent::Hit(hit) = event else {
        return None;
    };
    let [mode, raw_attr, permille] = subscriber.args.as_slice() else {
        return None;
    };
    // "When being attacked": additional damage riding on an attack is not another attack.
    if hit.target_uid != subscriber.owner_uid || hit.damage_from == HurtDamageFromType::Additional {
        return Some(Vec::new());
    }
    let marker = super::BuffActRuleOp::subscriber_from_applier(RuleOp::BuffFeatureMarker(
        crate::engine::manager::buff::BuffMarkerResult::new(
            subscriber.owner_uid,
            EffectType::Dot as i32,
            subscriber.buff_id,
            subscriber.key.definition.opcode,
        ),
    ));
    let attr_uid = match mode {
        0 => subscriber.source_uid,
        1 => subscriber.owner_uid,
        _ => return None,
    };
    let attr_id = AttrId::from_raw(*raw_attr)?;
    if !subscriber.owner_alive {
        return Some(vec![marker]);
    }
    let attr_uid = if attr_uid == 0 {
        subscriber.owner_uid
    } else {
        attr_uid
    };
    // 伤口 keeps the holder's attribute from when it was put on (capture 1040: 253 after
    // 尘酿鹰 arrived, 295 after it expired).
    let attribute = (*mode == 1)
        .then(|| {
            managers
                .buff
                .attr_snapshot(subscriber.buff_uid, subscriber.owner_uid, attr_id)
        })
        .flatten()
        .unwrap_or_else(|| managers.origin_attribute(attr_uid, attr_id));
    let amount = calculate_genesis(DamageFormulaInput::genesis(
        attribute,
        (*permille).max(0),
        modifiers::genesis_multiplier(
            managers,
            subscriber.source_uid,
            subscriber.owner_uid,
            modifiers::GenesisSource::Direct,
        ),
    ))
    .amount;
    // One tick per layer: 10-6's 流脓伤口 110050102 (`721#1#102#100`, 「最多叠加5层」) ticked 79
    // once at layer 1 and twice per hit at layer 2 (official 1106 R9-R11).
    // Separate copies already tick once each: 8-7 厄险's 2220003 (`721#1#102#200|601#100`, layer
    // 0) ticked once per copy (official 0210 R4: two copies, two ticks).
    let layers = crate::engine::manager::buff::configured_buff_layer_limit(subscriber.buff_id)
        .and_then(|limit| {
            managers
                .buff
                .snapshot(subscriber.owner_uid, subscriber.buff_uid)
                .and_then(|buff| buff.layer)
                .map(|layer| layer.clamp(1, limit))
        })
        .unwrap_or(1) as usize;
    if amount <= 0 {
        return Some(std::iter::repeat_n(marker, layers).collect());
    }
    let tick = vec![
        marker,
        super::BuffActRuleOp::subscriber_from_applier(RuleOp::Command(BattleCommand::Hp(
            HpCommand::Damage(HpDamage {
                origin: super::command_origin(subscriber)?,
                source_uid: subscriber.source_uid,
                target_uid: subscriber.owner_uid,
                amount,
                config_effect: 0,
                effect_kind: DamageEffectKind::Genesis,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: HurtInfoData {
                    from_uid: subscriber.source_uid,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 0,
                    damage_from: HurtDamageFromType::Buff,
                    buff_act_id: subscriber.key.definition.opcode,
                    buff_uid: subscriber.buff_uid,
                    hurt_effect_type: EffectType::Origindamage as i32,
                    display_amount: Some(amount),
                },
                leech: None,
            }),
        ))),
    ];
    Some(std::iter::repeat_n(tick, layers).flatten().collect())
}

#[cfg(test)]
mod tests;

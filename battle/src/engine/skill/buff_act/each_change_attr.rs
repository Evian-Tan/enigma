use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        buff::{ActiveBuffFeature, BuffGrant, BuffManager, SharedAttributeGrant},
        hp::{HpCommand, MaxHpAdjust},
    },
    skill::{
        buff_act::{self, registry::BuffActKind},
        rule::output::{BattleCommand, RuleOp},
    },
};

const ACT_ID: i32 = 834;

pub(crate) fn shared_critical_grant(
    managers: &BattleManagers,
    grant: BuffGrant,
) -> Option<SharedAttributeGrant> {
    let catalog = managers.catalog();
    let row = catalog.game_data().skill_buff.get(grant.buff_id)?;
    let (act, _) = row.features.split_once('#')?;
    if catalog.buff_act_definition(act.trim().parse().ok()?)?.kind != BuffActKind::EachChangeAttr {
        return None;
    }
    let features = managers.buff.definition_features(grant.buff_id);
    let [feature] = features.as_slice() else {
        return None;
    };
    let [_, source, 0, target, rate] = feature.values.as_slice() else {
        return None;
    };
    if !buff_act::is_kind(feature, BuffActKind::EachChangeAttr)
        || AttrId::from_raw(*source) != Some(AttrId::CriticalDmg)
        || AttrId::from_raw(*target) != Some(AttrId::CriticalDmg)
        || *rate <= 0
    {
        return None;
    }
    let source_uid = if grant.source_uid != 0 {
        grant.source_uid
    } else {
        grant.target_uid
    };
    let attr = AttrId::CriticalDmg;
    let previous = managers
        .buff
        .prior_self_share(source_uid, grant.buff_id, attr);
    let basis = managers
        .origin_attribute(source_uid, attr)
        .saturating_sub(previous);
    let value = scale_attribute(basis, *rate);
    Some(SharedAttributeGrant {
        grant,
        attr_snapshots: vec![(grant.target_uid, AttrId::CriticalDmg, value)],
        relation: None,
    })
}

fn scale_attribute(value: i32, rate: i32) -> i32 {
    (i64::from(value) * i64::from(rate) / 1000).clamp(i64::from(i32::MIN), i64::from(i32::MAX))
        as i32
}

pub(crate) fn definition_snapshot(
    managers: &BattleManagers,
    buff_id: i32,
    source_uid: i64,
    target_uid: i64,
) -> Vec<(i64, AttrId, i32)> {
    let mut snapshots = Vec::<(i64, AttrId, i32)>::new();
    for feature in managers
        .buff
        .definition_features(buff_id)
        .into_iter()
        .filter(|feature| buff_act::is_kind(feature, BuffActKind::EachChangeAttr))
    {
        let [_, source_attr, source_rate, target_attr, target_rate] = feature.values.as_slice()
        else {
            continue;
        };
        for (owner_uid, basis_uid, raw_attr, rate) in [
            (source_uid, target_uid, *source_attr, *source_rate),
            (target_uid, source_uid, *target_attr, *target_rate),
        ] {
            let Some(attr) = AttrId::from_raw(raw_attr) else {
                continue;
            };
            if rate == 0 || attr == AttrId::Hp {
                continue;
            }
            let value = scale_attribute(managers.origin_attribute(basis_uid, attr), rate);
            match snapshots.iter_mut().find(|(known_owner, known_attr, _)| {
                *known_owner == owner_uid && *known_attr == attr
            }) {
                Some((_, _, known)) => *known = known.saturating_add(value),
                None => snapshots.push((owner_uid, attr, value)),
            }
        }
    }
    snapshots
}

pub(crate) fn seed(managers: &mut BattleManagers) {
    for (buff_uid, buff_id, source_uid, target_uid) in managers.buff.each_change_attr_sources() {
        let snapshots = definition_snapshot(managers, buff_id, source_uid, target_uid);
        managers.buff.commit_attr_snapshots(buff_uid, &snapshots);
    }
}

pub fn supports(args: &[i32]) -> bool {
    // 天使娜娜's 灵与肉 (31000171, 834#101#40#101#40) also lends max HP to the caster.
    matches!(args, [source_attr, source_rate, target_attr, target_rate]
        if AttrId::from_raw(*source_attr).is_some_and(|attr| *source_rate == 0 || supported_attr(attr))
            && *source_rate >= 0
            && AttrId::from_raw(*target_attr).is_some_and(supported_attr)
            && *target_rate >= 0)
}

fn supported_attr(attr: AttrId) -> bool {
    matches!(
        attr,
        AttrId::Hp
            | AttrId::Attack
            | AttrId::RealityDef
            | AttrId::MentalDef
            | AttrId::CriticalRate
            | AttrId::CriticalDmg
    )
}

pub(crate) fn attribute_delta(
    buff_uid: i64,
    owner_uid: i64,
    amount: i32,
    attr_id: AttrId,
    buffs: &BuffManager,
) -> i32 {
    buffs
        .attr_snapshot(buff_uid, owner_uid, attr_id)
        .unwrap_or_default()
        .saturating_mul(amount)
}

pub fn max_hp_rule_op(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    amount_delta: i32,
) -> Option<RuleOp> {
    if !buff_act::is_kind(feature, BuffActKind::EachChangeAttr) || amount_delta == 0 {
        return None;
    }
    let [_, _, _, raw_attr, permille] = feature.values.as_slice() else {
        return None;
    };
    if AttrId::from_raw(*raw_attr) != Some(AttrId::Hp) {
        return None;
    }
    let source_uid = if feature.source_uid != 0 {
        feature.source_uid
    } else {
        feature.owner_uid
    };
    let delta = (i128::from(managers.hp.max_without_capacity(source_uid)) * i128::from(*permille)
        / 1000
        * i128::from(amount_delta))
    .clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
    let adjust = MaxHpAdjust {
        origin: buff_act::feature_command_origin(feature)?,
        source_uid,
        target_uid: feature.owner_uid,
        delta,
    };
    let hp = if lends_hp(feature, source_uid) {
        HpCommand::AdjustCapacity(adjust)
    } else {
        HpCommand::AdjustMax(adjust)
    };
    (delta != 0).then_some(RuleOp::Command(BattleCommand::Hp(hp)))
}

fn lends_hp(feature: &ActiveBuffFeature, source_uid: i64) -> bool {
    matches!(
        feature.values.as_slice(),
        [ACT_ID, source, 0, target, 100]
            if *source == AttrId::Hp.id() && *target == AttrId::Hp.id()
    ) && source_uid != feature.owner_uid
}

/// The caster's side of a two-way max HP exchange: it gains its rate of the holder's max HP,
/// read before the holder's own gain. Officially 天使娜娜's 灵与肉 raised 喀嚓喀嚓 1520 → 1942
/// (4% of 10573) and then 天使娜娜 10573 → 10633 (4% of 1520), both before the bound buff's
/// add (capture 0016, contract reply).
fn source_max_hp_rule_op(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    amount_delta: i32,
) -> Option<RuleOp> {
    if !buff_act::is_kind(feature, BuffActKind::EachChangeAttr) || amount_delta == 0 {
        return None;
    }
    let [_, raw_attr, permille, _, _] = feature.values.as_slice() else {
        return None;
    };
    if AttrId::from_raw(*raw_attr) != Some(AttrId::Hp) || *permille <= 0 {
        return None;
    }
    let source_uid = feature.source_uid;
    if source_uid == 0 || source_uid == feature.owner_uid {
        return None;
    }
    let delta = (i128::from(managers.hp.max_without_capacity(feature.owner_uid))
        * i128::from(*permille)
        / 1000
        * i128::from(amount_delta))
    .clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
    (delta != 0).then_some(RuleOp::Command(BattleCommand::Hp(HpCommand::AdjustMax(
        MaxHpAdjust {
            origin: buff_act::feature_command_origin(feature)?,
            source_uid: feature.owner_uid,
            target_uid: source_uid,
            delta,
        },
    ))))
}

pub fn transaction_rule_ops(
    managers: &BattleManagers,
    event: &crate::engine::event::payload::BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    let mut ops = super::attribute_transaction_rule_ops(
        managers,
        event,
        BuffActKind::EachChangeAttr,
        max_hp_rule_op,
        false,
    );
    for (feature, amount_delta) in
        super::changed_features(managers, event, BuffActKind::EachChangeAttr)
    {
        let Some(op) = source_max_hp_rule_op(managers, &feature, amount_delta) else {
            continue;
        };
        // Right after the holder's own gain from the same feature.
        let position = ops
            .iter()
            .position(|(known, op)| {
                known.buff_uid == feature.buff_uid
                    && known.values == feature.values
                    && matches!(op, RuleOp::Command(BattleCommand::Hp(_)))
            })
            .map_or(ops.len(), |index| index + 1);
        ops.insert(position, (feature, op));
    }
    ops
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spirit_contract_exchanges_max_hp_both_ways() {
        // 0016: 天使娜娜 (10573) bound 喀嚓喀嚓 (1520) with 灵与肉 (834#101#40#101#40):
        // 喀嚓喀嚓 1520 -> 1942 (4% of 10573), then 天使娜娜 10573 -> 10633 (4% of 1520).
        crate::test_support::init_config();
        let hero = |uid, hp| sonettobuf::FightEntityInfo {
            uid: Some(uid),
            team_type: Some(1),
            current_hp: Some(hp),
            attr: Some(sonettobuf::HeroAttribute {
                hp: Some(hp),
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&sonettobuf::Fight {
            attacker: Some(sonettobuf::FightTeam {
                entitys: vec![hero(10, 10_573), hero(20, 1_520)],
                ..Default::default()
            }),
            ..Default::default()
        });
        let feature = ActiveBuffFeature {
            owner_uid: 20,
            source_uid: 10,
            buff_uid: 1015,
            buff_id: 31000171,
            amount: 1,
            team_type: 1,
            owner_alive: true,
            act_type: "EachChangeAttr".to_owned(),
            effect_time: 0,
            effect_condition: 0,
            raw: "834#101#40#101#40".to_owned(),
            values: vec![ACT_ID, 101, 40, 101, 40],
        };
        let adjust = |op: Option<RuleOp>| match op {
            Some(RuleOp::Command(BattleCommand::Hp(HpCommand::AdjustMax(adjust)))) => {
                Some((adjust.source_uid, adjust.target_uid, adjust.delta))
            }
            _ => None,
        };

        assert_eq!(adjust(max_hp_rule_op(&managers, &feature, 1)), Some((10, 20, 422)));
        assert_eq!(
            adjust(source_max_hp_rule_op(&managers, &feature, 1)),
            Some((20, 10, 60))
        );
    }
}

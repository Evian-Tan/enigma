//! 战中选项 (buff act 1073 BattleSelection): a held buff offers options and the player answers
//! with `UseClothSkill` type 8 naming one of them.
//!
//! Official 12-22 captures (2026-12-14): the buff carries `[options…, 0]` while pending; a
//! choice rewrites it to `[option, 1]` and applies the option. Only options whose effect a
//! capture shows are accepted.

use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffActInfoMarkerResult, BuffCommand, BuffSetState},
        card::{CardAddFieldCard, CardChanges, CardCommand},
    },
    skill::buff_act::{feature_command_origin, is_kind, registry::BuffActKind},
};

/// What a chosen option does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OptionEffect {
    /// An unowned card joins the player's hand.
    FieldCard(i32),
}

fn option_effect(option: i32) -> Option<OptionEffect> {
    match option {
        // 12-22 「最后的术式」: the capture adds the same-named card 104331009 to the hand.
        3303014 => Some(OptionEffect::FieldCard(104_331_009)),
        // 12-22 「支援全局」: official 1642 (2026-12-15) adds card 104331010 the same way.
        3303015 => Some(OptionEffect::FieldCard(104_331_010)),
        _ => None,
    }
}

/// Skills an offered option can put into play, so the battle catalog loads them.
pub fn referenced_skills(options: &[i32]) -> Vec<i32> {
    options
        .iter()
        .filter_map(|option| match option_effect(*option)? {
            OptionEffect::FieldCard(skill_id) => Some(skill_id),
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct BattleSelectionOutcome {
    pub card: Option<CardChanges>,
    pub marker: BuffActInfoMarkerResult,
}

pub fn select(managers: &mut BattleManagers, option: i32) -> Option<BattleSelectionOutcome> {
    let effect = option_effect(option)?;
    let feature = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| {
            is_kind(feature, BuffActKind::BattleSelection)
                && feature
                    .values
                    .get(1..)
                    .is_some_and(|options| options.contains(&option))
        })?;
    let act_id = feature.act_id()?;
    let pending = managers
        .buff
        .snapshot(feature.owner_uid, feature.buff_uid)?
        .act_info
        .iter()
        .find(|info| info.act_id == Some(act_id))
        .is_some_and(|info| info.param.last() == Some(&0));
    if !pending {
        return None;
    }
    let card = match effect {
        OptionEffect::FieldCard(skill_id) => Some(
            managers
                .execute_card(CardCommand::AddFieldCard(CardAddFieldCard {
                    origin: feature_command_origin(&feature)?,
                    skill_id,
                    team_type: 1,
                }))
                .ok()?,
        ),
    };
    let params = vec![option, 1];
    let state = managers
        .execute_buff(BuffCommand::SetInternalState(BuffSetState {
            ex_info: None,
            origin: feature_command_origin(&feature)?,
            target_uid: feature.owner_uid,
            buff_uid: feature.buff_uid,
            params: None,
            act_info: Some(vec![sonettobuf::BuffActInfo {
                act_id: Some(act_id),
                param: params.clone(),
                str_param: Some(String::new()),
            }]),
        }))
        .ok()?;
    if state.change.refreshed.is_empty() {
        return None;
    }
    Some(BattleSelectionOutcome {
        card,
        marker: BuffActInfoMarkerResult {
            target_uid: feature.owner_uid,
            buff_uid: feature.buff_uid,
            act_id,
            params,
            str_param: Some(String::new()),
            team_type: 0,
        },
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_12_22_options_put_their_card_into_play() {
        // Official 1642: 3303014 adds 104331009 (最后的术式), 3303015 adds 104331010 (支援全局).
        assert_eq!(
            super::referenced_skills(&[3303014, 3303015, 3303016]),
            [104_331_009, 104_331_010]
        );
    }
}

use crate::engine::fight::rules::Side;
use sonettobuf::{Fight, FightEntityInfo};

use crate::engine::fight::defender::{Defender, monster_ids};

const DEFENDER_TEAM: i32 = Side::Defender.team_type();

#[derive(Debug, Clone, PartialEq)]
pub struct WaveAdvanced {
    pub wave: i32,
    pub entering_uids: Vec<i64>,
    pub fight: Fight,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WaveRoster {
    pub wave: i32,
    pub entering_uids: Vec<i64>,
    pub entitys: Vec<FightEntityInfo>,
    pub sub_entitys: Vec<FightEntityInfo>,
    pub sp_entitys: Vec<FightEntityInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct WaveManager {
    group_ids: Vec<i32>,
    current_index: usize,
    monster_max: usize,
    next_uid_offset: usize,
    next_special_offset: usize,
    // The round the wave advance reported for the current wave (0 for the opening wave). It
    // already names the round after the one the last enemy died in.
    entered_round: i32,
}

impl WaveManager {
    pub fn seed_with_catalog(catalog: crate::catalog::BattleCatalog, fight: &Fight) -> Self {
        let db = catalog.game_data();
        let Some(battle) = db.battle.get(fight.battle_id.unwrap_or_default()) else {
            return Self::default();
        };
        let group_ids = ids(&battle.monster_group_ids);
        let current_index = fight.cur_wave.unwrap_or(1).max(1) as usize - 1;
        let configured_offset: usize = group_ids
            .iter()
            .take(current_index.saturating_add(1))
            .filter_map(|group_id| db.monster_group.get(*group_id))
            .map(|group| monster_ids(&group.monster).len())
            .sum();
        let special_ids: std::collections::HashSet<i32> = group_ids
            .iter()
            .filter_map(|group_id| db.monster_group.get(*group_id))
            .flat_map(|group| monster_ids(&group.sp_monster))
            .collect();
        let pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(catalog, fight);
        let occupied = |include_specials: bool| {
            pool.entities()
                .filter(|entity| include_specials || !special_ids.contains(&entity.model_id))
                .filter_map(|entity| (entity.uid < 0).then_some(entity.uid.unsigned_abs() as usize))
                .max()
                .unwrap_or_default()
        };
        let occupied_offset = occupied(true);
        // Main monsters skip only uids taken by other mains: 2-10's wave-1 box -6 still standing
        // leaves wave 2 at -4 / -5, its own box at -7 (official 1846).
        let occupied_main_offset = occupied(false);
        // A later wave's special monsters are numbered after every wave's main monsters: 4-13
        // (battle 1407, 2+3+4+1 mains) brings -11, -12 and -13 with waves 2, 3 and 4 (official
        // capture 0021), and they stay on through the following waves.
        let all_mains: usize = group_ids
            .iter()
            .filter_map(|group_id| db.monster_group.get(*group_id))
            .map(|group| monster_ids(&group.monster).len())
            .sum();
        Self {
            group_ids,
            current_index,
            monster_max: battle.monster_max.max(0) as usize,
            next_uid_offset: configured_offset.max(occupied_main_offset),
            next_special_offset: all_mains.max(occupied_offset),
            entered_round: 0,
        }
    }

    #[cfg(test)]
    pub fn seed(fight: &Fight) -> Self {
        Self::seed_with_catalog(
            crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
            fight,
        )
    }

    pub(crate) fn advance(
        &mut self,
        catalog: crate::catalog::BattleCatalog,
    ) -> anyhow::Result<Option<WaveRoster>> {
        let next_index = self.current_index.saturating_add(1);
        let Some(&group_id) = self.group_ids.get(next_index) else {
            return Ok(None);
        };
        let (entitys, sub_entitys) = Defender::build_wave(
            catalog,
            group_id,
            self.monster_max,
            DEFENDER_TEAM,
            self.next_uid_offset,
        )?;
        let sp_entitys = Defender::build_wave_specials(
            catalog,
            group_id,
            self.monster_max,
            DEFENDER_TEAM,
            self.next_special_offset,
        )?;
        let entering_uids = entitys
            .iter()
            .chain(&sp_entitys)
            .filter_map(|entity| entity.uid)
            .collect::<Vec<_>>();
        self.next_uid_offset += entitys.len() + sub_entitys.len();
        self.next_special_offset += sp_entitys.len();
        self.current_index = next_index;

        Ok(Some(WaveRoster {
            wave: next_index as i32 + 1,
            entering_uids,
            entitys,
            sub_entitys,
            sp_entitys,
        }))
    }

    pub fn current_wave(&self) -> i32 {
        self.current_index as i32 + 1
    }

    /// The current wave's first full round: official 1003's wave 2 came in during round 6 and
    /// counted round 7 as its first.
    pub fn first_full_round(&self) -> i32 {
        self.entered_round.max(1)
    }

    pub(crate) fn mark_entered(&mut self, round: i32) {
        self.entered_round = round;
    }

    pub fn has_next_wave(&self) -> bool {
        self.current_index.saturating_add(1) < self.group_ids.len()
    }

    pub(crate) fn combat_capacity(&self) -> Option<i32> {
        (!self.group_ids.is_empty()).then_some(self.monster_max.min(4) as i32)
    }
}

fn ids(value: &str) -> Vec<i32> {
    value
        .split('#')
        .filter_map(|value| value.parse().ok())
        .collect()
}

pub fn entering_entities(change: &WaveAdvanced) -> impl Iterator<Item = &FightEntityInfo> {
    change
        .fight
        .defender
        .iter()
        .flat_map(|team| {
            team.entitys
                .iter()
                .chain(&team.sub_entitys)
                .chain(&team.sp_entitys)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::init_config;

    #[test]
    fn battle_config_owns_wave_order_and_monotonic_uids() {
        init_config();
        let fight = Fight {
            battle_id: Some(2514),
            cur_wave: Some(1),
            defender: Some(sonettobuf::FightTeam::default()),
            ..Default::default()
        };
        let mut waves = WaveManager::seed(&fight);
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());

        assert!(waves.has_next_wave());

        let second = waves.advance(catalog).unwrap().unwrap();
        assert_eq!(second.wave, 2);
        assert_eq!(second.entering_uids, vec![-3, -4]);
        assert_eq!(second.entitys.len(), 2);

        let third = waves.advance(catalog).unwrap().unwrap();
        assert_eq!(third.wave, 3);
        assert_eq!(third.entering_uids, vec![-5, -6]);
        assert!(waves.has_next_wave());
    }

    #[test]
    fn a_standing_special_does_not_push_the_next_mains_uids() {
        init_config();
        // 2-10 (battle 1208): wave 1's box -6 (120806) is still up when wave 2 enters; official
        // 1846 numbers the mains -4 / -5 and the new box -7.
        let fight = Fight {
            battle_id: Some(1208),
            cur_wave: Some(1),
            defender: Some(sonettobuf::FightTeam {
                entitys: vec![sonettobuf::FightEntityInfo {
                    uid: Some(-6),
                    model_id: Some(120806),
                    current_hp: Some(3),
                    team_type: Some(2),
                    position: Some(4),
                    entity_type: Some(2),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(3),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut waves = WaveManager::seed(&fight);
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());

        let second = waves.advance(catalog).unwrap().unwrap();
        assert_eq!(second.entering_uids, vec![-4, -5, -7]);
    }
}

use crate::{GameDB, building_bonus::BuildingBonus, room_level::RoomLevel};
use std::collections::HashMap;

#[repr(i32)]
enum ManufactureConstant {
    InitialBuilding = 6,
}

/// The client's `RoomResourceEnum.ResourceId.None`.
pub const ROOM_RESOURCE_NONE: i32 = 0;
/// The client's `RoomResourceEnum.ResourceId.River`.
pub const ROOM_RESOURCE_RIVER: i32 = 4;

/// Which resources each room block carries.
///
/// Built from block.json (define → seven resource ids, centre first) and
/// block_package_data.json (block → define). sonetto-data ships both tables empty; a
/// block missing from them carries nothing.
pub struct RoomBlockResources<'a> {
    define_of: HashMap<i32, i32>,
    resource_ids: HashMap<i32, &'a [i32]>,
}

impl RoomBlockResources<'_> {
    /// How many blocks have a known define.
    pub fn known_blocks(&self) -> usize {
        self.define_of
            .keys()
            .filter(|block_id| self.ids(**block_id).is_some())
            .count()
    }

    fn ids(&self, block_id: i32) -> Option<&[i32]> {
        self.define_of
            .get(&block_id)
            .and_then(|define_id| self.resource_ids.get(define_id))
            .copied()
    }

    /// Whether a placed block carries `resource`, as the client's
    /// `RoomBlockMO:getResourceList` reports it.
    ///
    /// Normally that list is the six edges, `resourceIds[1..7]`; the centre is not part
    /// of it. A block on a transport path reports river on every edge when any of its
    /// seven ids is river, and nothing otherwise.
    pub fn has_resource(&self, block_id: i32, resource: i32, on_transport_path: bool) -> bool {
        let Some(ids) = self.ids(block_id) else {
            return false;
        };
        if on_transport_path {
            let path_resource = if ids.contains(&ROOM_RESOURCE_RIVER) {
                ROOM_RESOURCE_RIVER
            } else {
                ROOM_RESOURCE_NONE
            };
            return resource == path_resource;
        }
        ids.get(1..7).is_some_and(|edges| edges.contains(&resource))
    }
}

#[cfg(test)]
impl<'a> RoomBlockResources<'a> {
    pub(crate) fn from_parts(
        define_of: HashMap<i32, i32>,
        resource_ids: HashMap<i32, &'a [i32]>,
    ) -> Self {
        Self {
            define_of,
            resource_ids,
        }
    }
}

impl GameDB {
    pub fn initial_room_rewards(&self) -> (Vec<i32>, Vec<i32>) {
        let packages = self
            .block_package
            .iter()
            .filter(|package| package.free)
            .map(|package| package.id)
            .collect();
        let buildings = self
            .manufacture_const
            .get(ManufactureConstant::InitialBuilding as i32)
            .and_then(|row| row.value.parse().ok())
            .filter(|id| self.room_building.get(*id).is_some())
            .into_iter()
            .collect();
        (packages, buildings)
    }

    pub fn room_level(&self, level: i32) -> Option<&RoomLevel> {
        self.room_level.iter().find(|row| row.level == level)
    }

    pub fn initial_room_level(&self) -> i32 {
        self.room_level
            .iter()
            .map(|row| row.level)
            .min()
            .unwrap_or_default()
    }

    pub fn building_bonus(&self, degree: i32) -> Option<&BuildingBonus> {
        self.building_bonus
            .iter()
            .filter(|row| row.build_degree <= degree)
            .max_by_key(|row| row.build_degree)
    }

    pub fn room_block_resources(&self) -> RoomBlockResources<'_> {
        let define_of = self
            .block_package_data
            .iter()
            .flat_map(|package| package.infos.iter())
            .filter_map(|info| {
                let block_id = i32::try_from(info.get("blockId")?.as_i64()?).ok()?;
                let define_id = i32::try_from(info.get("defineId")?.as_i64()?).ok()?;
                Some((block_id, define_id))
            })
            .collect();
        let resource_ids = self
            .block
            .iter()
            .map(|define| (define.define_id, define.resource_ids.as_slice()))
            .collect();
        RoomBlockResources {
            define_of,
            resource_ids,
        }
    }
}

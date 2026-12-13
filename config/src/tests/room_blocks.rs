use crate::{ROOM_RESOURCE_NONE, ROOM_RESOURCE_RIVER, RoomBlockResources};
use std::collections::HashMap;

const PLANT: i32 = 1;

fn resources<'a>(blocks: &[(i32, i32)], defines: &[(i32, &'a [i32])]) -> RoomBlockResources<'a> {
    RoomBlockResources::from_parts(
        blocks.iter().copied().collect(),
        defines.iter().copied().collect::<HashMap<_, _>>(),
    )
}

#[test]
fn only_the_six_edges_count_not_the_centre() {
    let resources = resources(
        &[(9001, 1), (9002, 2)],
        &[
            (1, &[ROOM_RESOURCE_RIVER, 0, 0, 0, 0, 0, 0]),
            (2, &[0, 0, 0, 0, 0, 0, ROOM_RESOURCE_RIVER]),
        ],
    );

    assert!(!resources.has_resource(9001, ROOM_RESOURCE_RIVER, false));
    assert!(resources.has_resource(9002, ROOM_RESOURCE_RIVER, false));
    assert_eq!(resources.known_blocks(), 2);
}

#[test]
fn a_block_on_a_transport_path_is_river_or_nothing() {
    let resources = resources(
        &[(9001, 1), (9002, 2)],
        &[
            (1, &[ROOM_RESOURCE_RIVER, PLANT, PLANT, 0, 0, 0, 0]),
            (2, &[0, PLANT, PLANT, 0, 0, 0, 0]),
        ],
    );

    assert!(resources.has_resource(9001, ROOM_RESOURCE_RIVER, true));
    assert!(!resources.has_resource(9001, PLANT, true));
    assert!(!resources.has_resource(9002, PLANT, true));
    assert!(resources.has_resource(9002, ROOM_RESOURCE_NONE, true));
    assert!(resources.has_resource(9002, PLANT, false));
}

#[test]
fn unknown_blocks_carry_nothing() {
    let resources = resources(&[(9001, 7)], &[(1, &[0, PLANT, 0, 0, 0, 0, 0])]);

    assert!(!resources.has_resource(9001, PLANT, false));
    assert!(!resources.has_resource(-1, PLANT, false));
    assert_eq!(resources.known_blocks(), 0);
}

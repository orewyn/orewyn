use super::*;

fn spot(x: f64, z: f64, yaw: f64) -> Spot {
    Spot { x, z, yaw }
}

#[test]
fn a_marker_counts_half_pixels_from_the_middle_and_stops_at_the_edge() {
    let map = MapData::fresh("minecraft:overworld", [0, 0], 1);
    // Scale 1 covers 256 blocks around [64, 64].
    assert_eq!(map.center, [64, 64]);
    let at = marker(&map, 0, spot(84.0, 44.0, 90.0), 0);
    assert_eq!((at.x, at.z, at.rotation), (20, -19, 4));
    let far = marker(&map, 0, spot(4_000.0, -4_000.0, -90.0), 0);
    assert_eq!((far.x, far.z, far.rotation), (127, -128, -4));
}

#[test]
fn a_player_off_the_map_is_marked_off_it() {
    let mut map = MapData::fresh("minecraft:overworld", [0, 0], 0);
    assert_eq!(player_kind(&map, spot(10.0, 10.0, 0.0)), Some(PLAYER));
    assert_eq!(player_kind(&map, spot(200.0, 10.0, 0.0)), Some(OFF));
    assert_eq!(player_kind(&map, spot(900.0, 10.0, 0.0)), None);
    map.unlimited = true;
    assert_eq!(player_kind(&map, spot(900.0, 10.0, 0.0)), Some(LIMITS));
}

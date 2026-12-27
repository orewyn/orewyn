use super::*;

/// Grass at height 64, and a step up to 70 from `z` 0 southwards.
struct Step;

impl Land for Step {
    fn column(&self, x: i32, z: i32) -> Option<Column> {
        (x < 40).then_some(Column {
            color: 1,
            height: if z < 0 { 64 } else { 70 },
            depth: 0,
        })
    }

    fn ceiling(&self) -> bool {
        false
    }
}

/// Sixteen passes cover every column.
fn drawn(map: &mut MapData, land: &impl Land) {
    for step in 1..=16 {
        draw(map, land, [0, 0], step);
    }
}

fn pixel(map: &MapData, x: i32, z: i32) -> u8 {
    let at = |v: i32, middle: i32| usize::try_from(v - middle + 64).unwrap();
    map.colors[at(z, map.center[1]) * SIDE + at(x, map.center[0])]
}

#[test]
fn land_is_shaded_by_the_step_from_the_north() {
    let mut map = MapData::fresh("minecraft:overworld", [0, 0], 0);
    drawn(&mut map, &Step);
    assert_eq!(pixel(&map, 0, -5), 4 + NORMAL);
    assert_eq!(pixel(&map, 0, 0), 4 + HIGH);
    assert_eq!(pixel(&map, 0, 5), 4 + NORMAL);
    // Nothing is loaded from x 40 on.
    assert_eq!(pixel(&map, 40, 0), 0);
    assert_ne!(pixel(&map, 39, 0), 0);
}

#[test]
fn a_pass_reports_what_it_changed_once() {
    let mut map = MapData::fresh("minecraft:overworld", [0, 0], 0);
    drawn(&mut map, &Step);
    assert_eq!(draw(&mut map, &Step, [0, 0], 1), None);
}

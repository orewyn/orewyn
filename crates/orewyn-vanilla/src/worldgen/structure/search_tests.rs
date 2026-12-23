//! What a search asks instead of building starts, against the starts that vanilla tried
//! (`reference/StructureReference.java`).

use super::tests::{REFERENCE, number, thorough, worlds};

/// `starts_with` says yes for the structure that vanilla started in a chunk, and no for the
/// others of its set. Most tries end in the wrong biome, so this is also the check that a
/// column ruled out without its height is one where vanilla starts nothing.
#[test]
fn the_cheap_check_matches_vanilla() {
    let worlds = worlds();
    let step = if thorough() { 1 } else { 3 };
    let (mut checked, mut started, mut wrong) = (0, 0, Vec::new());
    let tries = REFERENCE.lines().filter(|l| l.starts_with("try "));
    for line in tries.step_by(step) {
        let f: Vec<&str> = line.split(' ').collect();
        let Some(world) = worlds.get(&f[1].parse::<i64>().expect("seed")) else {
            continue;
        };
        let catalog = world.structures.catalog();
        let set = catalog.set(&format!("minecraft:{}", f[2])).expect("set");
        let chunk = (number(f[3]), number(f[4]));
        for (structure, _) in &catalog.sets[set].structures {
            let said = world
                .structures
                .starts_with(&world.terrain, set, *structure, chunk)
                .expect("starts_with");
            let id = &catalog.structures[*structure].id;
            let theirs = *id == format!("minecraft:{}", f[5]);
            checked += 1;
            started += usize::from(theirs);
            if said != theirs {
                wrong.push(format!("{line}: {id} is {said}"));
            }
        }
    }
    assert!(checked > 100 && started > 10, "{checked} {started}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

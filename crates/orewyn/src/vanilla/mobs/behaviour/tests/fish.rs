use super::*;
use crate::vanilla::mobs::behaviour::FishMind;

#[test]
fn a_fish_with_no_way_to_swim_starts_the_next_one_from_rest() {
    let mut floor = Floor {
        flooded: true,
        ..Floor::default()
    };
    let mut mind = FishMind::new(7);
    let speeds: Vec<f32> = (0..4_000)
        .map(|_| mind.tick(alone(), &mut floor).drive.ahead)
        .collect();

    let starts: Vec<f32> = speeds
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .map(|w| w[1])
        .collect();
    // An eighth of the way to its speed of 0.7.
    assert!(starts.len() > 1, "{starts:?}");
    assert!(starts.iter().all(|&s| s < 0.09), "{starts:?}");
}

use orewyn_shared::world::ticks::TickRandom;

use super::{RESTLESS, comes};

fn visits(rested: i32) -> usize {
    visits_on(rested, 2)
}

fn visits_on(rested: i32, hardness: u32) -> usize {
    let mut random = TickRandom::new(&[1]);
    (0..1000)
        .filter(|_| comes(rested, hardness, &mut random))
        .count()
}

#[test]
fn phantoms_leave_the_rested_alone_and_come_more_often_the_longer_one_is_awake() {
    assert_eq!(visits(0), 0);
    assert_eq!(visits(RESTLESS), 0);
    let (four_days, ten_days) = (visits(96_000), visits(240_000));
    assert!(four_days > 0, "{four_days}");
    assert!(ten_days > four_days, "{four_days} {ten_days}");
    assert_eq!(visits_on(240_000, 0), 0, "peaceful");
}

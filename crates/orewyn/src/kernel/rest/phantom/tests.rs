use orewyn_shared::world::ticks::TickRandom;

use super::{RESTLESS, comes};

fn visits(rested: i32) -> usize {
    let mut random = TickRandom::new(&[1]);
    (0..1000).filter(|_| comes(rested, &mut random)).count()
}

#[test]
fn phantoms_leave_the_rested_alone_and_come_more_often_the_longer_one_is_awake() {
    assert_eq!(visits(0), 0);
    assert_eq!(visits(RESTLESS), 0);
    let (four_days, ten_days) = (visits(96_000), visits(240_000));
    assert!(four_days > 0, "{four_days}");
    assert!(ten_days > four_days, "{four_days} {ten_days}");
}

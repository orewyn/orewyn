use super::Riding;
use crate::kernel::store::EntityId;

#[test]
fn seats_are_filled_in_order_and_freed() {
    let [a, b, c, boat, other] = [1, 2, 3, 10, 11].map(EntityId);
    let mut riding = Riding::default();
    assert!(riding.mount(a, boat, 2));
    assert!(riding.mount(b, boat, 2));
    assert!(!riding.mount(c, boat, 2), "no third seat");
    assert!(!riding.mount(a, other, 2), "one vehicle at a time");
    assert_eq!(riding.riders(boat), [a, b]);
    assert_eq!(riding.dismount(a), Some(boat));
    assert_eq!(riding.riders(boat), [b], "the second rider now steers");
    assert_eq!(riding.dismount(a), None);
    assert_eq!(riding.dismount(b), Some(boat));
    assert!(riding.vehicles().next().is_none());
}

#[test]
fn a_later_rider_can_take_the_helm() {
    let mut riding = Riding::default();
    let [a, b, boat] = [1, 2, 9].map(EntityId);
    assert!(riding.mount(a, boat, 2));
    assert!(riding.mount(b, boat, 2));
    riding.lead(b);
    assert_eq!(riding.riders(boat), [b, a]);
}

#[test]
fn a_successor_takes_the_seat_and_the_riders() {
    let mut riding = Riding::default();
    let [boat, old, new, player] = [1, 2, 3, 4].map(EntityId);
    assert!(riding.mount(old, boat, 2));
    assert!(riding.mount(player, old, 1));
    riding.succeed(old, new);
    assert_eq!(riding.riders(boat), [new]);
    assert_eq!(riding.riders(new), [player]);
    assert_eq!(riding.vehicle_of(player), Some(new));
    assert!(riding.riders(old).is_empty());
}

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

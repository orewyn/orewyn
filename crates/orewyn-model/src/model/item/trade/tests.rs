use std::sync::Arc;

use super::*;
use crate::model::item::ItemKind;

fn stack(name: &str, count: u8) -> ItemStack {
    let id = i32::try_from(name.len()).unwrap();
    ItemStack::new(&Arc::new(ItemKind::plain(name, id, 64)), count).unwrap()
}

fn offer(demand: i32, special_price: i32) -> Offer {
    Offer {
        cost: stack("minecraft:wheat", 20),
        cost_b: None,
        result: stack("minecraft:emerald", 1),
        uses: 0,
        max_uses: 16,
        reward_exp: true,
        xp: 2,
        special_price,
        price_multiplier: 0.05,
        demand,
    }
}

#[test]
fn demand_raises_the_price_and_never_lowers_it() {
    assert_eq!(offer(0, 0).price(), 20);
    assert_eq!(offer(7, 0).price(), 27);
    assert_eq!(offer(-10, 0).price(), 20);
    assert_eq!(offer(100, 0).price(), 64);
    assert_eq!(offer(0, -30).price(), 1);
}

#[test]
fn a_payment_covers_the_price_with_nothing_beside_it() {
    let offer = offer(2, 0);
    let wheat = |count| stack("minecraft:wheat", count);
    assert!(offer.paid_by(Some(&wheat(22)), None));
    assert!(!offer.paid_by(Some(&wheat(21)), None));
    assert!(!offer.paid_by(Some(&wheat(22)), Some(&wheat(1))));
}

#[test]
fn levels_need_10_70_150_and_250_experience() {
    let merchant = |level, xp| Merchant {
        profession: "minecraft:farmer".to_owned(),
        villager_type: "minecraft:plains".to_owned(),
        level,
        xp,
        offers: None,
    };
    for (level, need) in [(1, 10), (2, 70), (3, 150), (4, 250)] {
        assert!(!merchant(level, need - 1).levels_up());
        assert!(merchant(level, need).levels_up());
    }
    assert!(!merchant(5, 1000).levels_up());
}

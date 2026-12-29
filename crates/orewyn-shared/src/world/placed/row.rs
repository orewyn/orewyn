//! One placed entity, cart or boat as the host answers it.

use crate::world::db::Wire;
use crate::world::prelude::{String, Vec};

/// What `host:entities/read.placed` answers for one armour stand, item frame, painting, end
/// crystal, cushion, minecart or boat, as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedEntity {
    /// Its UUID, which names it in the calls that change it.
    pub uuid: u128,
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Where it is saved: the feet of a stand, a cart or a boat, the middle of what hangs.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// The eighths that the item of a frame is turned by. The value is 0 for the rest.
    pub turn: u8,
    /// What a stand wears or a frame holds, packed as [`crate::world::item_stacks`] says. The slot
    /// of a stand is main hand, off hand, feet, legs, chest or head, 0 to 5. The slot of a frame is
    /// 0. Empty slots are left out.
    pub items: Vec<u8>,
    /// The number of the dye colour of a cushion. There is none for the rest.
    pub color: Option<u8>,
}

impl Wire for PlacedEntity {
    fn put(&self, out: &mut Vec<u8>) {
        let [high, low] = [self.uuid >> 64, self.uuid].map(|half| {
            #[allow(clippy::cast_possible_truncation, reason = "half of a UUID")]
            let half = half as u64;
            half
        });
        high.put(out);
        low.put(out);
        self.kind.put(out);
        self.position.iter().for_each(|v| v.put(out));
        self.rotation.iter().for_each(|v| v.put(out));
        self.turn.put(out);
        self.items.put(out);
        self.color.unwrap_or(u8::MAX).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let [high, low] = [u64::take(input)?, u64::take(input)?];
        let kind = Wire::take(input)?;
        let [x, y, z] = [(); 3].map(|()| f64::take(input));
        let [yaw, pitch] = [(); 2].map(|()| f32::take(input));
        Some(Self {
            uuid: u128::from(high) << 64 | u128::from(low),
            kind,
            position: [x?, y?, z?],
            rotation: [yaw?, pitch?],
            turn: Wire::take(input)?,
            items: Wire::take(input)?,
            color: Some(u8::take(input)?).filter(|&c| c != u8::MAX),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::db;
    use alloc::vec;

    #[test]
    fn what_is_read_crosses_whole() {
        let one = PlacedEntity {
            uuid: 0x0123_4567_89ab_cdef_0011_2233_4455_6677,
            kind: "item_frame".into(),
            position: [1.0, -2.5, 3.0],
            rotation: [90.0, -45.0],
            turn: 7,
            items: vec![0, 0],
            color: Some(14),
        };
        let all = vec![one];
        assert_eq!(
            db::decode::<Vec<PlacedEntity>>(&db::encode(&all)),
            Some(all)
        );
    }
}

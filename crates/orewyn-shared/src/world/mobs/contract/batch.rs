//! The byte form of [`MobBatch`].

use alloc::vec::Vec;

use super::MobBatch;
use super::parts::{point, put_point};
use crate::world::db::Wire;

impl Wire for MobBatch {
    fn put(&self, out: &mut Vec<u8>) {
        self.players.put(out);
        self.peers.put(out);
        for points in [&self.undead, &self.feared] {
            u32::try_from(points.len()).unwrap_or(u32::MAX).put(out);
            for &p in points {
                put_point(p, out);
            }
        }
        self.mobs.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let players = Wire::take(input)?;
        let peers = Wire::take(input)?;
        let [undead, feared] = [(); 2].map(|()| {
            let n = u32::take(input)?;
            (0..n).map(|_| point(input)).collect::<Option<Vec<_>>>()
        });
        Some(Self {
            players,
            peers,
            undead: undead?,
            feared: feared?,
            mobs: Wire::take(input)?,
        })
    }
}

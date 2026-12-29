//! The falling blocks, primed TNT, boats and minecarts in the scene, which live with their chunks and get their
//! entity IDs here.

use std::collections::BTreeMap;

use super::scene::{Scene, input, turned};
use super::source::Source;
use crate::kernel::boat::Boats;
use crate::kernel::entity_tracking::Flags;
use crate::kernel::falling::Fallers;
use crate::kernel::minecart::Carts;
use crate::kernel::tick::State;
use crate::model::AppearanceFormat;

impl State {
    pub(super) fn add_falls(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let mut kept = BTreeMap::new();
        for (world, chunks) in &self.chunks {
            for (number, f) in chunks.falls.iter() {
                let key = (world.clone(), number);
                let id = self.tracking.falls.get(&key).copied();
                let id = id.unwrap_or_else(|| self.store.reserve());
                kept.insert(key, id);
                let uuid = Fallers::uuid(world, number);
                let (kind, source) = Source::in_the_air(uuid, f);
                let mut i = input(id, kind, f.position);
                i.velocity = f.velocity;
                scenes.entry(world.clone()).or_default().add(i, source);
            }
        }
        self.tracking.falls = kept;
    }

    pub(super) fn add_boats(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let mut kept = BTreeMap::new();
        let mut seen = BTreeMap::new();
        let format = self.player_settings.items.format.as_deref();
        let format = format.map(|f| -> &dyn AppearanceFormat { f });
        for (world, chunks) in &mut self.chunks {
            for (&number, b) in &mut chunks.boats.all {
                seen.insert((world.clone(), number), (b.kind, b.position));
                let key = (world.clone(), number);
                let id = self.tracking.boats.get(&key).copied();
                let id = id.unwrap_or_else(|| self.store.reserve());
                kept.insert(key, id);
                let kind = b.kind.id().trim_start_matches("minecraft:");
                let mut i = turned(input(id, kind, b.position), b.yaw, b.pitch);
                i.velocity = b.velocity;
                if b.on_ground {
                    i.flags = i.flags | Flags::ON_GROUND;
                }
                // Told once: paddles move between ticks, when the client says so.
                let paddled = std::mem::take(&mut b.paddled);
                if std::mem::take(&mut b.bubble_changed) || b.wobble.changed || paddled {
                    i.flags = i.flags | Flags::METADATA;
                }
                let source =
                    Source::Vehicle(Boats::uuid(world, number), b.kind.id(), b.metadata(format));
                scenes.entry(world.clone()).or_default().add(i, source);
            }
        }
        self.tracking.boats = kept;
        self.report_boats(seen);
    }

    pub(super) fn add_carts(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let mut kept = BTreeMap::new();
        let format = self.player_settings.items.format.as_deref();
        let format = format.map(|f| -> &dyn AppearanceFormat { f });
        for (world, chunks) in &mut self.chunks {
            for (&number, c) in &mut chunks.carts.all {
                let key = (world.clone(), number);
                let id = self.tracking.carts.get(&key).copied();
                let id = id.unwrap_or_else(|| self.store.reserve());
                kept.insert(key, id);
                let mut i = turned(
                    input(id, c.kind.id().trim_start_matches("minecraft:"), c.position),
                    c.yaw,
                    c.pitch,
                );
                i.velocity = c.velocity;
                if c.on_ground {
                    i.flags = i.flags | Flags::ON_GROUND;
                }
                if std::mem::take(&mut c.redescribed) || c.wobble.changed {
                    i.flags = i.flags | Flags::METADATA;
                }
                let source =
                    Source::Vehicle(Carts::uuid(world, number), c.kind.id(), c.metadata(format));
                scenes.entry(world.clone()).or_default().add(i, source);
            }
        }
        self.tracking.carts = kept;
    }
}

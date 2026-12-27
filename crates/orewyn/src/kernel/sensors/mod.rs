//! The sensor queries of `host:sensors`: at the end of a tick, one pass files the living
//! entities of each world asked about, and each mob learns what vanilla's sensors would
//! see. The answers go to the copies that asked, which get them in the next tick
//! ([ADR-0397](../../../../docs/adr/ADR-0397-sensors-answer-many-mobs-in-one-call.md)).

mod look;
mod rules;
mod world;

use std::collections::BTreeMap;

use orewyn_shared::world::db;
use orewyn_shared::world::sensors::{SenseAnswer, SenseQuery};

use self::look::{Asker, Ground};
use self::rules::Looks;
use self::world::{Crowd, Living};
use crate::kernel::entities::{Entity, living_size};
use crate::kernel::movement::Loaded;
use crate::kernel::tick::State;
use crate::kernel::worlds::{EntityKey, SenseBatch};
use crate::kernel::{EntityId, SENSORS_SENDER};
use crate::model::{EquipmentSlot, HostReply, MetadataValue};

/// The bits of the first value of an entity's synchronised data.
const CROUCHING: i8 = 0x02;
const INVISIBLE: i8 = 0x20;

fn looks_of(entity: &Entity) -> Looks {
    let flags = match entity.metadata.iter().find(|(index, _)| *index == 0) {
        Some((_, MetadataValue::Byte(flags))) => *flags,
        _ => 0,
    };
    Looks {
        sneaking: flags & CROUCHING != 0,
        invisible: flags & INVISIBLE != 0,
        ..Looks::default()
    }
}

impl State {
    /// Answers the sensor queries of this tick.
    pub(crate) fn tick_sensors(&mut self) {
        let batches = self.worlds.take_sense_work();
        if batches.is_empty() {
            return;
        }
        let mut crowds: BTreeMap<String, Crowd> = BTreeMap::new();
        for batch in &batches {
            if !crowds.contains_key(&batch.world) {
                let crowd = self.crowd(&batch.world);
                crowds.insert(batch.world.clone(), crowd);
            }
        }
        for batch in batches {
            let Some(crowd) = crowds.get(&batch.world) else {
                continue;
            };
            let answers = self.sense(&batch, crowd);
            let reply = HostReply {
                plugin: batch.plugin,
                ticket: batch.ticket,
                bytes: db::encode(&answers),
            };
            self.host_reply(SENSORS_SENDER, reply);
        }
    }

    /// The living entities and the players of a world.
    fn crowd(&mut self, world: &str) -> Crowd {
        let mut crowd = Crowd::default();
        for (&id, entity) in self.entities.all.of(world) {
            let Some(kind) = entity.kind.info().map(|k| k.name) else {
                continue;
            };
            let Some((width, height, eyes)) = living_size(kind) else {
                continue;
            };
            let [width, height, eyes] = [width, height, eyes].map(|v| v * entity.scale());
            crowd.add(
                id,
                Living {
                    uuid: entity.uuid,
                    kind,
                    owner: entity.owner.clone(),
                    feet: entity.position,
                    width: width.into(),
                    height: height.into(),
                    eyes: eyes.into(),
                    mode: None,
                    dead: false,
                    looks: looks_of(entity),
                },
            );
        }
        for (&uuid, &id) in &self.players {
            if self.members.get(&id).is_none_or(|w| w != world) {
                continue;
            }
            let Some((at, body, eyes)) = self.box_of(id) else {
                continue;
            };
            crowd.add(
                id,
                Living {
                    uuid,
                    kind: "player",
                    owner: None,
                    feet: at.block(),
                    width: body.max[0] - body.min[0],
                    height: body.max[1] - body.min[1],
                    eyes,
                    mode: Some(self.mode_of(id)),
                    dead: self.deaths.is_dead(id),
                    looks: self.player_looks(id),
                },
            );
        }
        crowd
    }

    /// Whether the mob `id` sees `player`, who is within `range` blocks as far as they show.
    pub(crate) fn mob_sees(&self, id: EntityId, player: EntityId, range: f64) -> bool {
        let Some(mob) = self.entities.all.get(&id) else {
            return false;
        };
        let size = mob
            .kind
            .info()
            .and_then(|k| Some((k.name, living_size(k.name)?)));
        let other = || {
            let target = self.entities.all.get(&player)?;
            let (.., eyes) = living_size(target.kind.info()?.name)?;
            Some((target.position, f64::from(eyes * target.scale())))
        };
        let of_player = self.box_of(player).map(|(at, _, eye)| (at.block(), eye));
        let (Some((kind, (.., eyes))), Some((at, eye))) = (size, of_player.or_else(other)) else {
            return false;
        };
        let eyes = eyes * mob.scale();
        let feet = mob.position;
        let shows = self.player_looks(player).visibility(kind);
        let chunks = self.chunks.get(mob.world());
        let ground = Ground {
            physics: chunks.and_then(|c| c.providers.physics.as_deref()),
            blocks: Loaded(chunks),
        };
        rules::in_range(rules::squared(feet, at), range, Some(shows))
            && ground.open(
                [feet[0], feet[1] + f64::from(eyes), feet[2]],
                [at[0], at[1] + eye, at[2]],
            )
    }

    fn player_looks(&self, player: EntityId) -> Looks {
        let worn = |slot| {
            self.item_in(player, slot)
                .map(|name| name.trim_start_matches("minecraft:").to_owned())
        };
        let head = worn(EquipmentSlot::Head);
        let rest = [
            EquipmentSlot::Chest,
            EquipmentSlot::Legs,
            EquipmentSlot::Feet,
        ];
        let armor =
            usize::from(head.is_some()) + rest.into_iter().filter(|&s| worn(s).is_some()).count();
        Looks {
            sneaking: self.bodies.get(&player).is_some_and(|b| b.stance.sneaking),
            // `ponytail:` no effect makes a player invisible yet; read it here once one does.
            invisible: false,
            armor: u8::try_from(armor).unwrap_or(4),
            head,
        }
    }

    fn sense(&self, batch: &SenseBatch, crowd: &Crowd) -> Vec<SenseAnswer> {
        let chunks = self.chunks.get(&batch.world);
        let ground = Ground {
            physics: chunks
                .and_then(|c| c.providers.physics.as_deref())
                .or_else(|| {
                    let trusted = self.player_settings.physics.get(&batch.world);
                    trusted.map(|p| &**p)
                }),
            blocks: Loaded(chunks),
        };
        let owned = &self.entities.owned;
        let answer = |query: &mut SenseQuery| {
            let key = EntityKey {
                plugin: batch.plugin.clone(),
                world: batch.world.clone(),
                number: query.number,
            };
            let id = owned.get(&key).copied();
            let senses = id.and_then(|id| {
                let asker = Asker {
                    id,
                    mob: crowd.get(id)?,
                    plugin: &batch.plugin,
                    world: &batch.world,
                };
                Some(asker.senses(crowd, &ground, query))
            });
            SenseAnswer {
                id: query.id,
                senses,
            }
        };
        // Each mob looks by itself; the answers keep the order of the queries.
        self.pool.map(&mut batch.queries.clone(), answer)
    }
}

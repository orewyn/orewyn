//! Who sleeps, who wakes, and the night that is skipped when enough do.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::sleep::Sleepers;

use crate::model::GameMode;
use orewyn_contracts::Part;

use super::Asleep;
use super::bed::DARK;
use crate::kernel::events::wire::WakeReason;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Vanilla's ticks of a day.
const DAY: u64 = 24_000;

impl State {
    pub(super) fn tick_sleep(&mut self) {
        let ended: Vec<(EntityId, WakeReason)> = self
            .rest
            .asleep
            .iter()
            .filter_map(|(&p, a)| Some((p, self.must_wake(p, a)?)))
            .collect();
        for (player, reason) in ended {
            self.get_up(player, reason);
        }
        let asleep: Vec<EntityId> = self.rest.asleep.keys().copied().collect();
        for player in asleep {
            // Against the last tick: healing in bed does not make up for a hit.
            let health = self.fighter(player).living.health;
            let asleep = self.rest.asleep.get_mut(&player);
            let before = asleep.map(|a| std::mem::replace(&mut a.health, health));
            if before.is_some_and(|b| health < b) {
                self.get_up(player, WakeReason::Hurt);
            }
        }
        // Without `vanilla:sleep` a plugin counts its sleepers and ends the night.
        if self.cfg.parts.on(Part::Sleep) {
            self.count_sleepers();
        }
    }

    /// Why a sleeper cannot stay in its bed, if it cannot.
    fn must_wake(&self, player: EntityId, asleep: &Asleep) -> Option<WakeReason> {
        if self.deaths.is_dead(player) {
            return Some(WakeReason::Hurt);
        }
        let moved = self.activity.positions.get(&player).is_some_and(|at| {
            let [x, _, z] = asleep.bed.map(f64::from);
            let [px, _, pz] = at.block();
            (px - x - 0.5).abs() > 1.0 || (pz - z - 0.5).abs() > 1.0
        });
        if moved || self.members.get(&player) != Some(&asleep.world) {
            return Some(WakeReason::Moved);
        }
        let day = self.cfg.parts.on(Part::Sleep)
            && self
                .chunks
                .get(&asleep.world)
                .is_some_and(|c| c.sky_darken() < DARK);
        if day {
            return Some(WakeReason::Day);
        }
        (!self.is_bed(&asleep.world, asleep.bed)).then_some(WakeReason::BedGone)
    }

    fn count_sleepers(&mut self) {
        if self.rest.asleep.is_empty() && self.rest.told.is_empty() {
            return;
        }
        let players: Vec<(EntityId, String)> =
            self.members.iter().map(|(&p, w)| (p, w.clone())).collect();
        for (world, count) in self.sleepers_by_world(&players) {
            self.end_count(&world, count, &players);
        }
    }

    /// Who is in each world, and how long each sleeper of it has slept.
    fn sleepers_by_world(&mut self, players: &[(EntityId, String)]) -> BTreeMap<String, Sleepers> {
        let mut worlds: BTreeMap<String, Sleepers> = BTreeMap::new();
        for (player, world) in players {
            let spectator = self.game_mode(*player) == GameMode::Spectator;
            let slept = self
                .rest
                .asleep
                .get(player)
                .map(|a| u32::try_from(self.tick.saturating_sub(a.since)).unwrap_or(u32::MAX));
            worlds
                .entry(world.clone())
                .or_default()
                .count(spectator, slept);
        }
        worlds
    }

    /// Tells the players of `world` of a changed count, and skips the night if enough sleep.
    fn end_count(&mut self, world: &str, count: Sleepers, players: &[(EntityId, String)]) {
        let rules = self.rules_of(world);
        let before = self.rest.told.get(world).copied().unwrap_or_default();
        if count.sleeping == 0 {
            self.rest.told.remove(world);
        } else {
            self.rest.told.insert(world.to_owned(), count);
        }
        let needed = count.needed(rules.int(PERCENTAGE));
        if count.announces(before, &rules) {
            let (key, args): (_, &[u32]) = if count.sleeping >= needed {
                ("sleep.skipping_night", &[])
            } else {
                ("sleep.players_sleeping", &[count.sleeping, needed])
            };
            for (player, _) in players.iter().filter(|(_, w)| w == world) {
                self.tell_line(*player, key, args, true);
            }
        }
        if let Some(skip) = count.night_skip(&rules, self.raining(world)) {
            if skip.clear_weather {
                self.weather_of(world).reset();
            }
            self.skip_night(world, skip.wake_time);
        }
    }

    fn skip_night(&mut self, world: &str, wake_time: bool) {
        if wake_time {
            let day = self.time_of(world).day;
            let morning = (day / DAY).saturating_add(1).saturating_mul(DAY);
            self.set_day_time(world, morning);
            self.worlds.set_day_time(world, morning);
            if let Some(chunks) = self.chunks.get_mut(world) {
                chunks.set_day_time(morning);
            }
        }
        let sleepers: Vec<EntityId> = self
            .rest
            .asleep
            .iter()
            .filter(|(_, a)| a.world == world)
            .map(|(&p, _)| p)
            .collect();
        for player in sleepers {
            self.get_up(player, WakeReason::Day);
        }
        self.rest.told.remove(world);
    }
}

const PERCENTAGE: orewyn_shared::world::game_rules::IntRule =
    orewyn_shared::world::game_rules::PLAYERS_SLEEPING_PERCENTAGE;

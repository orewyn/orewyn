//! Beacons and conduits that a plugin claims: it is told the players near the block and
//! answers what each of them gets. The core keeps the pyramid, the beam, the frame, the
//! screen and the block entity.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::claims::{Answer, Gift, Nearby, Question};
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::BeaconData;
use crate::model::{Effect, EffectInstance};
use orewyn_contracts::logs::{self, Quote};

/// How far to each side of the block, in x and z, a player is told of. Vanilla's beacon
/// reaches 50 blocks and its conduit 96.
const REACH: f64 = 128.0;
/// The most gifts of one answer that are taken.
const MOST: usize = 4096;
/// The longest gift, ten minutes: what a plugin gives around a block ends after it.
const LONGEST: i32 = 12_000;

impl State {
    /// Asks the plugin `owner` what the beacon at `pos`, with `layers` of pyramid, gives.
    pub(super) fn claimed_beacon(
        &mut self,
        world: &str,
        pos: Pos,
        owner: u16,
        layers: u8,
        beacon: BeaconData,
    ) {
        let (ids, players) = self.near_source(world, pos);
        let question = Question::Beacon {
            layers,
            primary: beacon.primary.map(Effect::name),
            secondary: beacon.secondary.map(Effect::name),
            players,
        };
        self.give_as_asked(world, pos, owner, question, &ids);
    }

    /// Asks the plugin `owner` what the conduit at `pos`, with `frame` blocks, gives.
    pub(super) fn claimed_conduit(&mut self, world: &str, pos: Pos, owner: u16, frame: u8) {
        let (ids, players) = self.near_source(world, pos);
        let question = Question::Conduit { frame, players };
        self.give_as_asked(world, pos, owner, question, &ids);
    }

    /// The players near the block, as entities and as the plugin is told of them.
    fn near_source(&self, world: &str, [x, _, z]: Pos) -> (Vec<EntityId>, Vec<Nearby>) {
        let [x, z] = [x, z].map(f64::from);
        let low = [x - REACH, f64::NEG_INFINITY, z - REACH];
        let high = [x + 1.0 + REACH, f64::INFINITY, z + 1.0 + REACH];
        let ids = self.players_in(world, low, high);
        let nearby = ids
            .iter()
            .filter_map(|&id| {
                Some(Nearby {
                    player: self.handles.ensure(id),
                    at: self.activity.positions.get(&id).map(Position::block)?,
                    wet: self.in_water_or_rain(id),
                })
            })
            .collect();
        (ids, nearby)
    }

    /// Gives what the plugin answers to the players that it was told of. A call that fails
    /// gives nothing until the next look.
    fn give_as_asked(
        &mut self,
        world: &str,
        pos: Pos,
        owner: u16,
        question: Question,
        told: &[EntityId],
    ) {
        let Some(Answer::Given(gifts)) = self.ask_station(world, pos, owner, question) else {
            return;
        };
        for gift in gifts.into_iter().take(MOST) {
            match self.read_gift(&gift, told) {
                Ok((player, effect)) => {
                    self.give_effect_to(player, effect);
                }
                Err(why) => {
                    let plugin = self.claims.id(owner);
                    let plugin = plugin.map_or_else(String::new, ToString::to_string);
                    if let Some(why) = logs::quote(&plugin, Quote::Refusal, why) {
                        tracing::warn!(
                            plugin.id = %plugin,
                            exception.message = %why,
                            "a gift of a station is dropped"
                        );
                    }
                }
            }
        }
    }

    fn read_gift(
        &self,
        gift: &Gift,
        told: &[EntityId],
    ) -> Result<(EntityId, EffectInstance), String> {
        let player = self.handles.resolve(gift.player);
        let player = player
            .filter(|p| told.contains(p))
            .ok_or("the player was not one of the question")?;
        let effect = Effect::from_name(&gift.effect)
            .ok_or_else(|| format!("no effect `{}`", gift.effect))?;
        if !(1..=LONGEST).contains(&gift.duration) {
            return Err(format!("no gift lasts {} ticks", gift.duration));
        }
        // An instant effect acts in every tick that it lasts.
        let duration = if effect.is_instant() {
            1
        } else {
            gift.duration
        };
        let instance = EffectInstance {
            ambient: true,
            ..EffectInstance::new(effect, gift.amplifier, duration)
        };
        Ok((player, instance))
    }
}

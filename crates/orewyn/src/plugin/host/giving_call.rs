//! The calls of `orewyn:block/station` that give effects: beacons and conduits.

use wasmtime::component::{ComponentType, Lift, Lower};

use crate::kernel::{Answer, Gift, Level, Nearby, PluginFault, Question};
use crate::plugin::BlockHook;
use crate::plugin::host::cell::Cell;
use crate::plugin::host::host_level::WitWorld;
use crate::plugin::host::station_call::{Answered, STATIONS};

#[derive(ComponentType, Lower)]
#[component(record)]
struct WitNearby {
    player: WitWorld,
    x: f64,
    y: f64,
    z: f64,
    wet: bool,
}

#[derive(ComponentType, Lift)]
#[component(record)]
struct WitGift {
    player: WitWorld,
    effect: String,
    amplifier: u8,
    duration: i32,
}

impl Cell {
    /// Asks the plugin what a beacon or conduit gives.
    pub(super) fn giving(
        &mut self,
        level: &mut Option<Box<Level>>,
        seed: u64,
        at: u64,
        question: &Question,
    ) -> Result<Answer, PluginFault> {
        self.claim_call(|copy| {
            let given = |(r,): Answered<Vec<WitGift>>| r.map(answer);
            match question {
                Question::Beacon {
                    layers,
                    primary,
                    secondary,
                    players,
                } => {
                    let players = nearby(players);
                    let params = |world: WitWorld| {
                        let players = players.as_slice();
                        (world, seed, at, *layers, *primary, *secondary, players)
                    };
                    let name = BlockHook::Beacon.export();
                    copy.with_level(level, STATIONS, name, params).map(given)
                }
                Question::Conduit { frame, players } => {
                    let players = nearby(players);
                    let params = |world: WitWorld| (world, seed, at, *frame, players.as_slice());
                    let name = BlockHook::Conduit.export();
                    copy.with_level(level, STATIONS, name, params).map(given)
                }
                _ => Err(PluginFault::Failed("not a source of effects".to_owned())),
            }
        })
    }
}

fn nearby(players: &[Nearby]) -> Vec<WitNearby> {
    let wit = |p: &Nearby| {
        let [x, y, z] = p.at;
        WitNearby {
            player: p.player.into(),
            x,
            y,
            z,
            wet: p.wet,
        }
    };
    players.iter().map(wit).collect()
}

fn answer(gifts: Vec<WitGift>) -> Answer {
    let gift = |g: WitGift| Gift {
        player: g.player.into(),
        effect: g.effect,
        amplifier: g.amplifier,
        duration: g.duration,
    };
    Answer::Given(gifts.into_iter().map(gift).collect())
}

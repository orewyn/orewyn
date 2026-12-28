//! The calls of `orewyn:block/station`.

use wasmtime::component::{ComponentType, Lift};

use crate::kernel::{
    Answer, Brewed, Charted, ContainerChoice, Lent, Offered, PluginFault, Question, Reforged,
    Reground, Smelted,
};
use crate::model::item::MapChange;
use crate::plugin::BlockHook;
use crate::plugin::host::cell::Cell;
use crate::plugin::host::claim_call::{STATION, STATION_VERSION};
use crate::plugin::host::host_level::WitWorld;

pub(super) const STATIONS: (&str, &str) = (STATION, STATION_VERSION);

#[derive(ComponentType, Lift)]
#[component(record)]
struct WitSmelted {
    becomes: Vec<u8>,
    time: u16,
    experience: f32,
}

#[derive(ComponentType, Lift)]
#[component(record)]
struct WitBrewed {
    bottles: Vec<u8>,
    time: u16,
}

#[derive(ComponentType, Lift)]
#[component(record)]
struct WitOffer {
    needs: u32,
    levels: u32,
    lapis: u8,
    becomes: Vec<u8>,
}

#[derive(ComponentType, Lift)]
#[component(record)]
struct WitForged {
    becomes: Vec<u8>,
    levels: u32,
    used: u8,
}

#[derive(ComponentType, Lift)]
#[component(record)]
struct WitGround {
    becomes: Vec<u8>,
    experience: u32,
}

#[derive(ComponentType, Lift, Clone, Copy)]
#[component(enum)]
#[repr(u8)]
#[allow(dead_code, reason = "the plugin makes them")]
enum WitCharted {
    #[component(name = "copy")]
    Copy,
    #[component(name = "scale")]
    Scale,
    #[component(name = "lock")]
    Lock,
}

/// The record `container-loot`, which goes both ways.
#[derive(ComponentType, Lift, wasmtime::component::Lower)]
#[component(record)]
struct WitContainerLoot {
    table: String,
    seed: i64,
    luck: f32,
}

pub(super) type Answered<T> = (Result<T, String>,);

impl Cell {
    /// Asks the plugin what a station does.
    pub(crate) fn station(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        question: &Question,
    ) -> Result<Answer, PluginFault> {
        match question {
            Question::Smelt { input } => self.claim_call(|copy| {
                let params = |world: WitWorld| (world, seed, at, input.as_slice());
                let name = BlockHook::Smelt.export();
                copy.with_level::<_, Answered<Option<WitSmelted>>>(level, STATIONS, name, params)
                    .map(|(r,)| {
                        r.map(|s| {
                            Answer::Smelted(s.map(|s| Smelted {
                                becomes: s.becomes,
                                time: s.time,
                                experience: s.experience,
                            }))
                        })
                    })
            }),
            Question::Brew {
                ingredient,
                bottles,
            } => self.claim_call(|copy| {
                let params =
                    |world: WitWorld| (world, seed, at, ingredient.as_slice(), bottles.as_slice());
                let name = BlockHook::Brew.export();
                copy.with_level::<_, Answered<Option<WitBrewed>>>(level, STATIONS, name, params)
                    .map(|(r,)| {
                        r.map(|b| {
                            Answer::Brewed(b.map(|b| Brewed {
                                bottles: b.bottles,
                                time: b.time,
                            }))
                        })
                    })
            }),
            Question::Offers {
                player,
                item,
                seed: enchanting,
            } => self.claim_call(|copy| {
                let params = |world: WitWorld| {
                    let player: WitWorld = (*player).into();
                    (world, seed, at, player, item.as_slice(), *enchanting)
                };
                let name = BlockHook::Enchant.export();
                copy.with_level::<_, Answered<Vec<Option<WitOffer>>>>(level, STATIONS, name, params)
                    .map(|(r,)| {
                        r.map(|o| Answer::Offers(o.into_iter().map(|o| o.map(offered)).collect()))
                    })
            }),
            Question::Smith { items } => self.claim_call(|copy| {
                let params = |world: WitWorld| (world, seed, at, items.as_slice());
                let name = BlockHook::Smith.export();
                copy.with_level::<_, Answered<Option<Vec<u8>>>>(level, STATIONS, name, params)
                    .map(|(r,)| r.map(Answer::Smithed))
            }),
            Question::Forge {
                player,
                creative,
                input,
                addition,
                name: typed,
            } => self.claim_call(|copy| {
                let params = |world: WitWorld| {
                    let player: WitWorld = (*player).into();
                    let (input, addition) = (input.as_slice(), addition.as_slice());
                    let typed = typed.as_str();
                    (world, seed, at, player, *creative, input, addition, typed)
                };
                let name = BlockHook::Forge.export();
                copy.with_level::<_, Answered<Option<WitForged>>>(level, STATIONS, name, params)
                    .map(|(r,)| r.map(|f| Answer::Forged(f.map(reforged))))
            }),
            Question::Grind { .. } | Question::Weave { .. } | Question::Chart { .. } => {
                self.shaping(level, seed, at, question)
            }
            Question::Beacon { .. } | Question::Conduit { .. } => {
                self.giving(level, seed, at, question)
            }
            Question::FillLoot {
                vehicle,
                opener,
                asked,
            } => self.claim_call(|copy| {
                let params = |world: WitWorld| {
                    let opener: Option<WitWorld> = (*opener).map(Into::into);
                    let asked = WitContainerLoot {
                        table: asked.table.clone(),
                        seed: asked.seed,
                        luck: asked.luck,
                    };
                    (world, seed, at, vehicle.as_deref(), opener, asked)
                };
                let name = BlockHook::Loot.export();
                copy.with_level::<_, Answered<Option<WitContainerLoot>>>(
                    level, STATIONS, name, params,
                )
                .map(|(r,)| {
                    r.map(|l| {
                        Answer::Loot(l.map(|l| ContainerChoice {
                            table: l.table,
                            seed: l.seed,
                            luck: if l.luck.is_finite() { l.luck } else { 0.0 },
                        }))
                    })
                })
            }),
        }
    }
}

impl Cell {
    /// The questions of a grindstone, a loom and a cartography table.
    fn shaping(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        question: &Question,
    ) -> Result<Answer, PluginFault> {
        self.claim_call(|copy| match question {
            Question::Grind { items } => {
                let params = |world: WitWorld| (world, seed, at, items.as_slice());
                let name = BlockHook::Grind.export();
                copy.with_level::<_, Answered<Option<WitGround>>>(level, STATIONS, name, params)
                    .map(|(r,)| r.map(|g| Answer::Ground(g.map(reground))))
            }
            Question::Weave { items, pattern } => {
                let params =
                    |world: WitWorld| (world, seed, at, items.as_slice(), pattern.as_str());
                let name = BlockHook::Weave.export();
                copy.with_level::<_, Answered<Option<Vec<u8>>>>(level, STATIONS, name, params)
                    .map(|(r,)| r.map(Answer::Woven))
            }
            Question::Chart { items } => {
                let params = |world: WitWorld| (world, seed, at, items.as_slice());
                let name = BlockHook::Chart.export();
                copy.with_level::<_, Answered<Option<WitCharted>>>(level, STATIONS, name, params)
                    .map(|(r,)| r.map(|c| Answer::Charted(c.map(charted))))
            }
            _ => Err(PluginFault::Failed("not a question of a result".to_owned())),
        })
    }
}

fn charted(charted: WitCharted) -> Charted {
    match charted {
        WitCharted::Copy => Charted::Copy,
        WitCharted::Scale => Charted::Change(MapChange::Scale),
        WitCharted::Lock => Charted::Change(MapChange::Lock),
    }
}

fn offered(offer: WitOffer) -> Offered {
    Offered {
        needs: offer.needs,
        levels: offer.levels,
        lapis: offer.lapis,
        becomes: offer.becomes,
    }
}

fn reforged(forged: WitForged) -> Reforged {
    Reforged {
        becomes: forged.becomes,
        levels: forged.levels,
        used: forged.used,
    }
}

fn reground(ground: WitGround) -> Reground {
    Reground {
        becomes: ground.becomes,
        experience: ground.experience,
    }
}

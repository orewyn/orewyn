//! What a step does to players and tables outside its world. Players of the world get their
//! message at once; the rest waits in the list of the world until the step ends, so that two
//! worlds can run a step at the same time
//! ([ADR-3982](../../../../../docs/adr/ADR-3982-a-world-runs-until-plugins-must-hear-it.md)).

use uuid::Uuid;

use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::EntityKey;
use crate::model::{CombatCommand, DeathMessage, Deed, PlayerCommand, WorldEffect};

/// One thing for outside the world. Who it is for is looked up when it is carried out.
#[derive(Debug)]
pub(crate) enum Held {
    /// A command for every player of another world.
    Others(PlayerCommand),
    /// The death message of `dead`, for the players of other worlds that may read it.
    Death { dead: String, message: DeathMessage },
    /// An effect that every world hears, for the players of other worlds.
    Heard {
        effect: WorldEffect,
        except: Option<EntityId>,
    },
    /// A command for one player, if it is online.
    Player(Uuid, PlayerCommand),
    /// The scores and the team of a holder that goes.
    ForgetScores(String),
    /// An entity that its plugin no longer has.
    ForgetEntity(EntityKey),
    /// A blow on a player or mob of another world.
    Strike(Box<Blow>),
    /// What a player of another world did, for their advancements.
    Deed(EntityId, Box<Deed>),
    /// A sound at a player of another world, which they alone hear.
    SoundTo(EntityId, String),
}

impl State {
    /// The players of one world.
    pub(crate) fn players_of(&self, world: &str) -> Vec<EntityId> {
        let here = |p: &EntityId| self.members.get(p).is_some_and(|w| w == world);
        self.players.values().copied().filter(here).collect()
    }

    /// The players of every other world.
    fn players_outside(&self, world: &str) -> Vec<EntityId> {
        let away = |p: &EntityId| self.members.get(p).is_none_or(|w| w != world);
        self.players.values().copied().filter(away).collect()
    }

    /// Keeps `held` of `world` until the step ends. Outside a step it is carried out at once.
    pub(crate) fn at_step_end(&mut self, world: &str, held: Held) {
        if let Some(held) = self.staged.hold(world, held) {
            self.carry_out(world, held);
        }
    }

    /// Carries out what the step that ended held, in the order of the worlds.
    pub(crate) fn apply_held(&mut self) {
        for (world, held) in self.staged.take_held() {
            self.carry_out(&world, held);
        }
    }

    fn carry_out(&mut self, world: &str, held: Held) {
        match held {
            Held::Others(command) => {
                for player in self.players_outside(world) {
                    self.send_command(player, command.clone());
                }
            }
            Held::Death { dead, message } => {
                for player in self.players_outside(world) {
                    if self.worlds.tells_death(&dead, &self.player_name(player)) {
                        let told = CombatCommand::Announce(message.clone());
                        self.send_command(player, PlayerCommand::Combat(told));
                    }
                }
            }
            Held::Heard { effect, except } => {
                for player in self.players_outside(world) {
                    if !self.left_out(player, except) {
                        self.send_command(player, PlayerCommand::Effect(effect));
                    }
                }
            }
            Held::Player(uuid, command) => {
                if let Some(&player) = self.players.get(&uuid) {
                    self.send_command(player, command);
                }
            }
            Held::ForgetScores(holder) => self.end_scores(holder),
            Held::ForgetEntity(key) => self.worlds.forget_entities(|k| *k == key),
            Held::Strike(blow) => self.strike(*blow),
            Held::Deed(player, deed) => self.tell_deed(player, || *deed),
            Held::SoundTo(player, name) => self.ring(player, &name),
        }
    }
}

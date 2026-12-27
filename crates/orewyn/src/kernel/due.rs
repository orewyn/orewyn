//! What a client holds until it is told another. A send of it that finds the player's command
//! queue full makes it due, and it stays due until the queue takes it, so a full queue only
//! delays it. Its value is read as it is sent
//! ([ADR-0656](../../../docs/adr/ADR-0656-held-values-are-due-when-their-send-is-dropped.md)).

use crate::model::{CombatCommand, PlayerCommand, WeatherShown};
use orewyn_shared::world::game_rules::{LIMITED_CRAFTING, REDUCED_DEBUG_INFO};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod classify;

/// Something that a client holds, in the order in which the due ones are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Held {
    SimulationDistance,
    ViewDistance,
    GameMode,
    Abilities,
    OperatorLevel,
    CommandTree,
    ReducedDebugInfo,
    LimitedCrafting,
    Difficulty,
    Ticking,
    TickStep,
    Border,
    Weather,
    ServerLinks,
    TabList,
    Vanished,
    Experience,
    Vitals,
    LastDeath,
    Air,
    Frozen,
    HotbarSlot,
    Window,
}

impl State {
    /// Every client is to be told the value.
    pub(crate) fn owe_all(&mut self, held: Held) {
        let players = self.clients.keys();
        self.play.due.extend(players.map(|&player| (player, held)));
    }

    /// One client is to be told the value.
    pub(crate) fn owe(&mut self, player: EntityId, held: Held) {
        self.play.due.insert((player, held));
    }

    /// Whether the client has not been told the value yet.
    pub(crate) fn owes(&self, player: EntityId, held: Held) -> bool {
        self.play.due.contains(&(player, held))
    }

    /// A command did not fit: what it told the client of is due.
    pub(crate) fn owe_dropped(&mut self, player: EntityId, command: &PlayerCommand) {
        if let Some(held) = classify::held_by(command) {
            self.owe(player, held);
        }
    }

    /// Queues what is due. What does not fit is due again.
    pub(crate) fn tell_due(&mut self) {
        self.play
            .due
            .retain(|(player, _)| self.clients.contains_key(player));
        for (player, held) in self.play.due.clone() {
            self.tell_held(player, held);
        }
    }

    /// Queues one value of one client, if it is due.
    pub(crate) fn tell_held(&mut self, player: EntityId, held: Held) {
        // A send that does not fit puts it back.
        if !self.play.due.remove(&(player, held)) {
            return;
        }
        // The kernel holds the old slot until the plugins answer the client's switch.
        if held == Held::HotbarSlot && self.actions.slot_waits(player) {
            self.owe(player, held);
            return;
        }
        match held {
            Held::ReducedDebugInfo | Held::LimitedCrafting | Held::Border | Held::Weather => {
                self.tell_from_save(player, held);
            }
            Held::Ticking | Held::TickStep => {
                let shown = self.ticking.shown(held);
                self.send_unrecorded(player, PlayerCommand::Time(shown));
            }
            Held::Vitals => self.send_vitals(player),
            Held::Window => self.show_window(player),
            _ => {
                if let Some(command) = self.current(player, held) {
                    self.send_command(player, command);
                }
            }
        }
    }

    /// The command that tells a client what it holds now.
    fn current(&mut self, player: EntityId, held: Held) -> Option<PlayerCommand> {
        Some(match held {
            Held::SimulationDistance => {
                PlayerCommand::SimulationDistance(self.cfg.simulation_distance)
            }
            Held::ViewDistance => PlayerCommand::ViewDistance(self.player_settings.view_distance),
            Held::GameMode => {
                let row = self.worlds.client_of(player)?;
                PlayerCommand::GameMode(row.mode, row.abilities)
            }
            Held::Abilities => PlayerCommand::Abilities(self.worlds.client_of(player)?.abilities),
            Held::OperatorLevel => PlayerCommand::OperatorLevel(self.level_of(player)),
            Held::CommandTree => PlayerCommand::CommandTree(self.command_tree(player)),
            Held::Difficulty => {
                let world = self.members.get(&player)?.clone();
                PlayerCommand::Difficulty(self.difficulty_of(&world))
            }
            Held::ServerLinks => PlayerCommand::ServerLinks(self.links_of(player)),
            Held::TabList => {
                let (header, footer) = self.tracking.tab.header_told(player)?;
                PlayerCommand::TabList { header, footer }
            }
            Held::Vanished => PlayerCommand::Vanished(self.tracking.tab.vanished_told(player)?),
            Held::Experience => PlayerCommand::Experience(self.experience(player)),
            Held::LastDeath => {
                let place = self.deaths.last(player).cloned();
                PlayerCommand::Combat(CombatCommand::LastDeath(place))
            }
            Held::Air => PlayerCommand::Combat(CombatCommand::Air(self.exposure(player).air)),
            Held::Frozen => {
                PlayerCommand::Combat(CombatCommand::Frozen(self.exposure(player).frozen))
            }
            Held::HotbarSlot => PlayerCommand::HeldSlot(self.inventory(player).selected),
            // Sent by `tell_held` itself.
            Held::ReducedDebugInfo
            | Held::LimitedCrafting
            | Held::Border
            | Held::Weather
            | Held::Ticking
            | Held::TickStep
            | Held::Vitals
            | Held::Window => return None,
        })
    }

    /// Tells what starts from a saved file. A replay does not have the file, so these sends
    /// are left out of its records, as the first ones are.
    fn tell_from_save(&mut self, player: EntityId, held: Held) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        match held {
            Held::ReducedDebugInfo => {
                let on = self.rules_of(&world).bool(REDUCED_DEBUG_INFO);
                self.send_unrecorded(player, PlayerCommand::ReducedDebugInfo(on));
            }
            Held::LimitedCrafting => {
                let on = self.rules_of(&world).bool(LIMITED_CRAFTING);
                self.send_unrecorded(player, PlayerCommand::LimitedCrafting(on));
            }
            Held::Border => {
                let border = Box::new(self.border_of(&world));
                self.send_unrecorded(player, PlayerCommand::Border(border));
            }
            Held::Weather => {
                let levels = self.weather_levels(&world);
                for shown in [
                    WeatherShown::Raining(levels.is_raining()),
                    WeatherShown::Rain(levels.rain()),
                    WeatherShown::Thunder(levels.thunder()),
                ] {
                    self.send_unrecorded(player, PlayerCommand::Weather(shown));
                }
            }
            _ => {}
        }
    }
}

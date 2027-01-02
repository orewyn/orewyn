//! The tables that are keyed by player, and how they come back.

use std::collections::BTreeMap;

use tokio::sync::mpsc;
use uuid::Uuid;

use super::Split;
use crate::kernel::actions::Actions;
use crate::kernel::acts::Acts;
use crate::kernel::advancements::Watched;
use crate::kernel::changes::Changes;
use crate::kernel::chunks::Stream;
use crate::kernel::death::Deaths;
use crate::kernel::entity_acts::EntityActs;
use crate::kernel::fakes::Fakes;
use crate::kernel::melee::Melee;
use crate::kernel::pause::PlayState;
use crate::kernel::plugin_progress::News;
use crate::kernel::replay::Sends;
use crate::kernel::rest::Rest;
use crate::kernel::spectate::Cameras;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tracking::Body;
use crate::kernel::view_distance::Views;
use crate::model::PlayerCommand;
type Statistics = crate::kernel::Shared<crate::model::statistics::Statistics>;

/// The player tables of one part of the state.
#[derive(Default)]
pub(crate) struct PlayerTables {
    pub(super) players: BTreeMap<Uuid, EntityId>,
    pub(super) clients: BTreeMap<EntityId, mpsc::Sender<PlayerCommand>>,
    pub(super) members: BTreeMap<EntityId, String>,
    pub(super) streams: BTreeMap<EntityId, Stream>,
    pub(super) views: Views,
    pub(super) statistics: BTreeMap<EntityId, Statistics>,
    pub(super) advancements: BTreeMap<EntityId, Watched>,
    pub(super) bodies: BTreeMap<EntityId, Body>,
    pub(super) cameras: Cameras,
    pub(super) melee: Melee,
    pub(super) deaths: Deaths,
    pub(super) rest: Rest,
    pub(super) fakes: Fakes,
    pub(super) changes: Changes,
    pub(super) actions: Actions,
    pub(super) acts: Acts,
    pub(super) entity_acts: EntityActs,
    pub(super) news: News,
    pub(super) play: PlayState,
    pub(super) sends: BTreeMap<EntityId, Sends>,
}

impl State {
    /// Takes them back.
    pub(crate) fn join_players(&mut self, tables: PlayerTables) {
        let PlayerTables {
            mut players,
            clients,
            members,
            streams,
            views,
            statistics,
            advancements,
            bodies,
            cameras,
            melee,
            deaths,
            rest,
            fakes,
            changes,
            actions,
            acts,
            entity_acts,
            news,
            play,
            sends,
        } = tables;
        self.players.append(&mut players);
        self.clients.join(clients);
        self.members.join(members);
        self.streams.join(streams);
        self.views.join(views);
        self.statistics.join(statistics);
        self.advancements.join(advancements);
        self.bodies.join(bodies);
        self.cameras.join(cameras);
        self.melee.join(melee);
        self.deaths.join(deaths);
        self.rest.join(rest);
        self.fakes.join(fakes);
        self.changes.join(changes);
        self.actions.join(actions);
        self.acts.join(acts);
        self.entity_acts.join(entity_acts);
        self.news.join(news);
        self.play.join(play);
        self.sends.join(sends);
    }
}

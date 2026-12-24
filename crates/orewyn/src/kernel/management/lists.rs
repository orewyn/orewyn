//! Calls on the four access lists. The store changes and tells; this names the
//! players and does to those online what the change means for them.

use std::net::IpAddr;

use crate::model::{
    BanEdit, BanRecord, IpBanEdit, IpBanRecord, ListCall, ManagementReply, Message, OperatorEdit,
    OperatorRecord, PlayerRef,
};
use uuid::Uuid;

use crate::kernel::commands::REASON;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Vanilla's source of a ban that names none.
const SOURCE: &str = "Management server";

/// The same call with its entries and keys looked up; those that cannot be
/// are left out.
fn map<T, K, U, V>(
    call: ListCall<T, K>,
    entry: impl FnMut(T) -> Option<U>,
    key: impl FnMut(K) -> Option<V>,
) -> ListCall<U, V> {
    match call {
        ListCall::Get => ListCall::Get,
        ListCall::Set(all) => ListCall::Set(all.into_iter().filter_map(entry).collect()),
        ListCall::Add(more) => ListCall::Add(more.into_iter().filter_map(entry).collect()),
        ListCall::Remove(keys) => ListCall::Remove(keys.into_iter().filter_map(key).collect()),
        ListCall::Clear => ListCall::Clear,
    }
}

impl State {
    fn key(&self, of: &PlayerRef) -> Option<Uuid> {
        self.resolve(of).map(|p| p.id)
    }

    pub(super) fn manage_allowlist(
        &mut self,
        call: ListCall<PlayerRef, PlayerRef>,
    ) -> ManagementReply {
        let call = map(call, |p| self.resolve(&p), |p| self.key(&p));
        ManagementReply::Players(self.commands.access.edit_allowlist(call))
    }

    fn operator(&self, edit: &OperatorEdit) -> Option<OperatorRecord> {
        let player = self.resolve(&edit.player)?;
        let bypasses = edit.bypasses_player_limit.unwrap_or_else(|| {
            let ops = self.commands.access.edit_operators(ListCall::Get);
            ops.iter()
                .any(|o| o.player.id == player.id && o.bypasses_player_limit)
        });
        Some(OperatorRecord {
            player,
            permission_level: edit
                .permission_level
                .unwrap_or_else(|| self.commands.access.live().operator_level()),
            bypasses_player_limit: bypasses,
        })
    }

    pub(super) fn manage_operators(
        &mut self,
        call: ListCall<OperatorEdit, PlayerRef>,
    ) -> ManagementReply {
        let call = map(call, |o| self.operator(&o), |p| self.key(&p));
        let before: Vec<(EntityId, u8)> = self
            .players
            .iter()
            .map(|(id, p)| (*p, self.commands.access.level(*id)))
            .collect();
        let operators = self.commands.access.edit_operators(call);
        for (player, level) in before {
            let now = self
                .player_id(player)
                .map_or(0, |id| self.commands.access.level(id));
            if now != level {
                self.set_level(player, now);
            }
        }
        ManagementReply::Operators(operators)
    }

    fn ban_record(&self, edit: BanEdit) -> Option<BanRecord> {
        Some(BanRecord {
            player: self.resolve(&edit.player)?,
            reason: edit.reason.unwrap_or_else(|| REASON.to_owned()),
            source: edit.source.unwrap_or_else(|| SOURCE.to_owned()),
            expires: edit.expires,
        })
    }

    pub(super) fn manage_bans(&mut self, call: ListCall<BanEdit, PlayerRef>) -> ManagementReply {
        let adds = matches!(call, ListCall::Set(_) | ListCall::Add(_));
        let call = map(call, |b| self.ban_record(b), |p| self.key(&p));
        let bans = self.commands.access.edit_bans(call);
        if adds {
            let banned: Vec<EntityId> = bans
                .iter()
                .filter_map(|b| self.players.get(&b.player.id).copied())
                .collect();
            for player in banned {
                self.disconnect(player, Message::key("multiplayer.disconnect.banned"));
            }
        }
        ManagementReply::Bans(bans)
    }

    fn ip_ban_record(&self, edit: IpBanEdit) -> Option<IpBanRecord> {
        let ip: IpAddr = match edit.ip {
            Some(ip) => ip.parse().ok()?,
            None => *self.addresses.get(&self.online(&edit.player?)?)?,
        };
        Some(IpBanRecord {
            ip,
            reason: edit.reason.unwrap_or_else(|| REASON.to_owned()),
            source: edit.source.unwrap_or_else(|| SOURCE.to_owned()),
            expires: edit.expires,
        })
    }

    pub(super) fn manage_ip_bans(&mut self, call: ListCall<IpBanEdit, String>) -> ManagementReply {
        let adds = matches!(call, ListCall::Set(_) | ListCall::Add(_));
        let call = map(call, |b| self.ip_ban_record(b), |ip| ip.parse().ok());
        let bans = self.commands.access.edit_ip_bans(call);
        if adds {
            let banned: Vec<EntityId> = self
                .players
                .values()
                .copied()
                .filter(|p| {
                    let address = self.addresses.get(p);
                    address.is_some_and(|a| bans.iter().any(|b| b.ip == *a))
                })
                .collect();
            for player in banned {
                self.disconnect(player, Message::key("multiplayer.disconnect.ip_banned"));
            }
        }
        ManagementReply::IpBans(bans)
    }
}

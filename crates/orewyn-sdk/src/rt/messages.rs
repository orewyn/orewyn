//! Gives each message of a tick to the handler of its sender.

/// The sender of the answer of a reload of the data packs.
const PACKS_SENDER: &str = "host:data-packs/manage";

use super::Instance;
use crate::ctx::Ctx;
use crate::world::orewyn::plugin::types as t;

pub(super) fn route(inst: &mut dyn Instance, ctx: &mut Ctx, m: &t::Message) {
    if senses(inst, ctx, m) {
    } else if m.sender == crate::db::SENDER {
        inst.database(ctx, &crate::db::reply(m.seq, &m.payload));
    } else if m.sender == crate::schedule::SENDER {
        if let Ok(name) = core::str::from_utf8(&m.payload) {
            inst.timer(ctx, name);
        }
    } else if m.sender.starts_with("host:commands/") {
        commands(inst, ctx, m);
    } else if m.sender == crate::structures::SENDER {
        inst.located(ctx, &crate::structures::reply(m.seq, &m.payload));
    } else if m.sender == crate::settings::SENDER {
        inst.settings_changed(ctx, &crate::settings::changed(&m.payload));
    } else if m.sender == crate::profiles::SENDER {
        inst.profiled(ctx, &crate::profiles::reply(m.seq, &m.payload));
    } else if m.sender == crate::jobs::SENDER {
        inst.job_done(ctx, &crate::jobs::done(m.seq, &m.payload));
    } else if m.sender == crate::cluster::SENDER {
        inst.cluster_done(ctx, &crate::cluster::answer(m.seq, &m.payload));
    } else if m.sender == crate::images::SENDER {
        inst.rendered(ctx, &crate::images::reply(m.seq, &m.payload));
    } else if m.sender == crate::http::REPLY_SENDER {
        inst.http_reply(ctx, &crate::http::reply(m.seq, &m.payload));
    } else if m.sender == crate::http::SENDER {
        if let Some(request) = crate::http::incoming(m.seq, &m.payload) {
            inst.http(ctx, &request);
        }
    } else if m.sender == crate::blocks::WRITER {
        #[cfg(orewyn_worlds)]
        if let Some(advance) = ctx.advance_builds {
            advance(ctx);
        }
    } else if m.sender.starts_with(crate::blocks::SENDER) {
        blocks(inst, ctx, m);
    }
}

/// Saves, paths found, what mobs see, what listeners heard, how a reload of the data packs and a
/// game test ended. False is for another message.
fn senses(inst: &mut dyn Instance, ctx: &mut Ctx, m: &t::Message) -> bool {
    if m.sender == crate::paths::SENDER {
        inst.pathed(ctx, &crate::paths::reply(m.seq, &m.payload));
    } else if m.sender == crate::nbt_data::SENDER {
        inst.data_read(ctx, &crate::nbt_data::reply(m.seq, &m.payload));
    } else if m.sender == crate::inventory::SLOTS_SENDER {
        inst.item_slots_read(ctx, &crate::inventory::slots_reply(m.seq, &m.payload));
    } else if m.sender == crate::sensors::SENDER {
        inst.sensed(ctx, &crate::sensors::reply(m.seq, &m.payload));
    } else if m.sender == crate::vibrations::SENDER {
        if let Some(heard) = crate::vibrations::heard(&m.payload) {
            inst.heard(ctx, &heard);
        }
    } else if m.sender == crate::instance::SAVED_SENDER {
        inst.saved(ctx, &crate::instance::saved(m.seq, &m.payload));
    } else if m.sender == PACKS_SENDER {
        #[cfg(orewyn_worlds)]
        inst.data_packs_reloaded(ctx, &crate::data_packs::reply(m.seq, &m.payload));
    } else if m.sender == crate::game_tests::SENDER {
        if let Some(ended) = crate::game_tests::Ended::read(m.seq, &m.payload) {
            inst.test_ended(ctx, &ended);
        }
    } else {
        return false;
    }
    true
}

/// The answers of `host:commands/run`: a line that ran, words resolved, or the commands of a source.
fn commands(inst: &mut dyn Instance, ctx: &mut Ctx, m: &t::Message) {
    if m.sender == crate::cmd::resolve::SENDER {
        if let Some(resolved) = crate::cmd::Resolved::read(&m.payload) {
            inst.resolved(ctx, &resolved);
        }
    } else if m.sender == crate::cmd::list::SENDER {
        if let Some(listed) = crate::cmd::Listed::read(&m.payload) {
            inst.fetched_commands(ctx, &listed);
        }
    } else if let Some(ran) = crate::cmd::Ran::read(&m.payload) {
        inst.command_ran(ctx, &ran);
    }
}

/// The answers of `host:blocks`: a search for points, a claim of one, a growth, a search for
/// the nearest, or a fetch.
fn blocks(inst: &mut dyn Instance, ctx: &mut Ctx, m: &t::Message) {
    if m.sender == crate::blocks::POINTS {
        inst.points_found(ctx, &crate::blocks::points(m.seq, &m.payload));
    } else if m.sender == crate::blocks::BIOMES {
        inst.fetched_biomes(ctx, &crate::blocks::biomes(m.seq, &m.payload));
    } else if m.sender == crate::blocks::NEAREST {
        inst.located_nearest(ctx, &crate::blocks::nearest(m.seq, &m.payload));
    } else if m.sender == crate::blocks::CLAIMS {
        inst.point_claimed(ctx, &crate::blocks::claimed(m.seq, &m.payload));
    } else if m.sender == crate::blocks::GROWN {
        inst.grew(ctx, &crate::blocks::grown(m.seq, &m.payload));
    } else {
        inst.fetched(ctx, &crate::blocks::reply(m.seq, &m.payload));
    }
}

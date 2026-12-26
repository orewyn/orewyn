//! Gives each message of a tick to the handler of its sender.

use super::Instance;
use crate::ctx::Ctx;
use crate::world::orewyn::plugin::types as t;

// complexity: 21, from before the limit (#1446)
pub(super) fn route(inst: &mut dyn Instance, ctx: &mut Ctx, m: &t::Message) {
    if m.sender == crate::db::SENDER {
        inst.database(ctx, &crate::db::reply(m.seq, &m.payload));
    } else if m.sender == crate::schedule::SENDER {
        if let Ok(name) = core::str::from_utf8(&m.payload) {
            inst.timer(ctx, name);
        }
    } else if m.sender.starts_with("host:commands/") {
        commands(inst, ctx, m);
    } else if m.sender == crate::structures::SENDER {
        inst.located(ctx, &crate::structures::reply(m.seq, &m.payload));
    } else if m.sender == crate::paths::SENDER {
        pathed(inst, ctx, m);
    } else if m.sender == crate::sensors::SENDER {
        sensed(inst, ctx, m);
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

/// The answers of `host:commands/run`: a line that ran, or words resolved.
fn commands(inst: &mut dyn Instance, ctx: &mut Ctx, m: &t::Message) {
    if m.sender == crate::cmd::resolve::SENDER {
        if let Some(resolved) = crate::cmd::Resolved::read(&m.payload) {
            inst.resolved(ctx, &resolved);
        }
    } else if let Some(ran) = crate::cmd::Ran::read(&m.payload) {
        inst.command_ran(ctx, &ran);
    }
}

fn pathed(inst: &mut dyn Instance, ctx: &mut Ctx, m: &t::Message) {
    if let Some(reply) = crate::paths::reply(m.seq, &m.payload) {
        inst.pathed(ctx, &reply);
    }
}

fn sensed(inst: &mut dyn Instance, ctx: &mut Ctx, m: &t::Message) {
    if let Some(reply) = crate::sensors::reply(m.seq, &m.payload) {
        inst.sensed(ctx, &reply);
    }
}

/// The answers of `host:blocks/read`: a search for points, or a fetch.
fn blocks(inst: &mut dyn Instance, ctx: &mut Ctx, m: &t::Message) {
    if m.sender == crate::blocks::POINTS {
        inst.points_found(ctx, &crate::blocks::points(m.seq, &m.payload));
    } else {
        inst.fetched(ctx, &crate::blocks::reply(m.seq, &m.payload));
    }
}

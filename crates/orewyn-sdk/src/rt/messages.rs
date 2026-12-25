//! Gives each message of a tick to the handler of its sender.

use super::Instance;
use crate::ctx::Ctx;
use crate::messages::Message;

// complexity: 25, from before the limit (#1446)
pub(super) fn route(inst: &mut dyn Instance, ctx: &mut Ctx, m: &Message) {
    if m.from_world == crate::db::SENDER {
        inst.database(ctx, &crate::db::reply(m.seq, &m.payload));
    } else if m.from_world == crate::schedule::SENDER {
        if let Ok(name) = core::str::from_utf8(&m.payload) {
            inst.timer(ctx, name);
        }
    } else if m.from_world == crate::structures::SENDER {
        inst.located(ctx, &crate::structures::reply(m.seq, &m.payload));
    } else if m.from_world == crate::paths::SENDER {
        if let Some(reply) = crate::paths::reply(m.seq, &m.payload) {
            inst.pathed(ctx, &reply);
        }
    } else if m.from_world == crate::sensors::SENDER {
        if let Some(reply) = crate::sensors::reply(m.seq, &m.payload) {
            inst.sensed(ctx, &reply);
        }
    } else if m.from_world == crate::settings::SENDER {
        inst.settings_changed(ctx, &crate::settings::changed(&m.payload));
    } else if m.from_world == crate::profiles::SENDER {
        inst.profiled(ctx, &crate::profiles::reply(m.seq, &m.payload));
    } else if m.from_world == crate::jobs::SENDER {
        inst.job_done(ctx, &crate::jobs::done(m.seq, &m.payload));
    } else if m.from_world == crate::cluster::SENDER {
        inst.cluster_done(ctx, &crate::cluster::answer(m.seq, &m.payload));
    } else if m.from_world == crate::images::SENDER {
        inst.rendered(ctx, &crate::images::reply(m.seq, &m.payload));
    } else if m.from_world == crate::http::REPLY_SENDER {
        inst.http_reply(ctx, &crate::http::reply(m.seq, &m.payload));
    } else if m.from_world == crate::http::SENDER {
        if let Some(request) = crate::http::incoming(m.seq, &m.payload) {
            inst.http(ctx, &request);
        }
    } else if m.from_world == crate::blocks::WRITER {
        #[cfg(orewyn_worlds)]
        if let Some(advance) = ctx.advance_builds {
            advance(ctx);
        }
    } else if m.from_world == crate::blocks::SENDER {
        inst.fetched(ctx, &crate::blocks::reply(m.seq, &m.payload));
    } else {
        inst.message(ctx, m);
    }
}

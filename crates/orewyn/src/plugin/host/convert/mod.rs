//! Between the kernel's types and the generated WIT types.

use crate::kernel::{Command, QueryInput, ScopeContext, TickInput, TickOutput, WriteColumn};
use crate::model::{Extra, SampleEntry, Span, StatusRequest, StatusView, Style, Text};

mod act_events;
mod build_events;
mod changes;
mod client;
mod effect_events;
mod entity_act_events;
mod events;
mod item_events;
mod life;
mod pack;
mod rest;
mod ride;

use crate::plugin::host::bindings::host::types::handles;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;
use crate::plugin::host::bindings::orewyn::status::ping;

/// The level of a line that a plugin logs as a warning.
const WARN: u8 = 3;

pub(crate) fn text_to_wit(t: &Text) -> Vec<ping::Span> {
    t.spans
        .iter()
        .map(|s| ping::Span {
            text: s.text.clone(),
            color: s.color.clone(),
            style: s.style.0,
            extra: s.extra.as_deref().map(Extra::to_parts),
        })
        .collect()
}

/// A text of a plugin. It refuses a part that the client cannot read; the
/// kernel checks the items of hovers, which only it knows.
pub(crate) fn text_from_wit(spans: Vec<ping::Span>) -> Result<Text, String> {
    let span = |s: ping::Span| {
        let extra = s.extra.map(|b| Extra::from_parts(&b, &|_| true));
        Ok(Span {
            text: s.text,
            color: s.color,
            style: Style(s.style),
            extra: extra.transpose()?.map(Box::new),
        })
    };
    let spans = spans.into_iter().map(span).collect::<Result<_, String>>()?;
    let mut text = Text { spans };
    text.drop_plugin_clicks();
    Ok(text)
}

pub(crate) fn sample_to_wit(s: &SampleEntry) -> ping::SampleEntry {
    ping::SampleEntry {
        name: s.name.clone(),
        uuid: s.uuid.to_string(),
    }
}

fn view_to_wit(v: &StatusView) -> ping::StatusView {
    ping::StatusView {
        motd: text_to_wit(&v.motd),
        version_name: v.version_name.clone(),
        protocol: v.protocol,
        online: v.online,
        max: v.max,
        sample: v.sample.iter().map(sample_to_wit).collect(),
        favicon: v.favicon.clone(),
    }
}

pub(crate) fn request_to_wit(r: &StatusRequest) -> ping::PingRequest {
    ping::PingRequest {
        client_protocol: r.connection.protocol,
        host: r.connection.host.clone(),
        port: r.connection.port,
        remote_ip: r.connection.remote_ip.to_string(),
        online: r.online,
        defaults: view_to_wit(&r.defaults),
    }
}

fn query_to_wit(q: QueryInput) -> wit::QueryResult {
    wit::QueryResult {
        query: q.name,
        rows: q.rows,
        handles_unchanged: q.handles.is_none(),
        handles: q.handles.unwrap_or_default(),
        columns: q
            .columns
            .into_iter()
            .map(|c| wit::Column {
                component: c.component,
                unchanged: c.data.is_none(),
                data: c.data.unwrap_or_default(),
            })
            .collect(),
    }
}

/// The input of a call as the guest reads it. What can be large is moved, not copied.
#[must_use]
pub fn input_to_wit(input: TickInput) -> wit::TickInput {
    wit::TickInput {
        tick: input.tick,
        queries: input.queries.into_iter().map(query_to_wit).collect(),
        decide: input.decide.into_iter().map(events::batch_to_wit).collect(),
        react: input
            .react
            .into_iter()
            .map(events::reaction_to_wit)
            .collect(),
        apply: input.apply.map(events::apply_to_wit),
        events: input
            .events
            .into_iter()
            .map(|e| wit::WorldEvent {
                event: e.event.to_owned(),
                player: handles::PlayerHandle {
                    slot: e.player.slot,
                    generation: e.player.generation,
                },
                world_name: e.world,
                other_world: e.other,
                entity: e.entity.map(|i| wit::EntityInfo {
                    kind: i.kind,
                    plugin: i.plugin,
                    number: i.number,
                    uuid_high: uuid::Uuid::from_u128(i.uuid).as_u64_pair().0,
                    uuid_low: uuid::Uuid::from_u128(i.uuid).as_u64_pair().1,
                    x: i.position[0],
                    y: i.position[1],
                    z: i.position[2],
                }),
                chunk: e.chunk.map(|[x, z]| wit::ChunkInfo { x, z }),
            })
            .collect(),
        messages: input
            .messages
            .into_iter()
            .map(|m| wit::Message {
                from_world: m.from,
                from_region: m.from_region.map_or(0, |r| r.0),
                seq: m.seq,
                payload: m.payload,
            })
            .collect(),
    }
}

/// The scope context as the guest reads it.
#[must_use]
pub fn context_to_wit(c: &ScopeContext) -> wit::ScopeContext {
    wit::ScopeContext {
        scope: c.scope.as_str().to_owned(),
        world_name: c.world.clone(),
        world_handle: handles::WorldHandle {
            slot: c.handle.slot,
            generation: c.handle.generation,
        },
        region_key: c.region.map_or(0, |r| r.0),
    }
}

/// What the guest returned, as the kernel reads it.
#[must_use]
pub fn output_from_wit(out: wit::TickOutput) -> TickOutput {
    let mut refused = Vec::new();
    let decided = out
        .decided
        .into_iter()
        .map(|batch| events::decided_from_wit(batch, &mut refused))
        .collect();
    let mut output = TickOutput {
        writes: out
            .writes
            .into_iter()
            .map(|w| WriteColumn {
                query: w.query,
                component: w.component,
                data: w.data,
            })
            .collect(),
        commands: out
            .commands
            .into_iter()
            .map(|c| match c {
                wit::Command::Log(l) => Command::Log {
                    level: l.level,
                    message: l.message,
                },
                wit::Command::Raise(r) => Command::Raise {
                    event: r.event,
                    payload: r.payload,
                },
            })
            .collect(),
        decided,
        verdict: out.verdict.map(|v| crate::kernel::events::wire::Verdict {
            failed_check: v.failed_check,
        }),
        overran: false,
    };
    output
        .commands
        .extend(refused.into_iter().map(|why| Command::Log {
            level: WARN,
            message: format!("a decision was dropped: {why}"),
        }));
    output
}

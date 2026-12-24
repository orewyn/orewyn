//! The host contract `host:profiles/lookup`: checks what is asked, asks the profile service
//! beside the tick and gives the answer back to the copy that asked
//! ([ADR i0529](../../../../docs/adr/i0529-plugins-look-up-profiles.md)).

use std::sync::Arc;
use std::time::Duration;

use orewyn_shared::world::profiles::{Answer, encode};
use uuid::Uuid;
use wasmtime::component::LinkerInstance;

use crate::kernel::{Job, Sender, Worlds};
use crate::model::{EdgeLink, HostReply, ProfileSource, Who, valid_name};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::services::HostServices;

/// The profile service as plugins reach it. The default has none: a lookup gets its number
/// and no answer, which is what a replay needs, because the recording holds the answers.
#[derive(Default)]
pub struct PluginProfiles {
    live: Option<(Arc<dyn ProfileSource>, EdgeLink)>,
}

impl PluginProfiles {
    /// Plugins ask `source`; the answers go to the kernel through `link`.
    #[must_use]
    pub fn new(source: Arc<dyn ProfileSource>, link: EdgeLink) -> Self {
        Self {
            live: Some((source, link)),
        }
    }

    fn submit(&self, who: Who, mut reply: Box<HostReply>) {
        let Some((source, link)) = &self.live else {
            return;
        };
        let link = link.clone();
        source.profile(
            who,
            Box::new(move |answer: Answer| {
                reply.bytes = encode(&answer);
                // A plugin waits for the reply, so a full queue is tried again.
                while let Err(back) = link.profiled(reply) {
                    reply = back;
                    std::thread::sleep(Duration::from_millis(5));
                }
            }),
        );
    }
}

/// Defines `by-name` and `by-uuid` for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds, f) = (
        Arc::clone(services),
        Arc::clone(worlds),
        function.to_owned(),
    );
    crate::plugin::host::later::link(def, function, "look up a profile", move |data, args| {
        let who = who(&f, args)?;
        let caller = &data.caller;
        let ticket = worlds
            .open_job(
                &Sender {
                    plugin: &caller.plugin,
                    world: caller.world.as_deref(),
                    region: caller.region,
                },
                Job::Profile,
            )
            .map_err(failed)?;
        let reply = Box::new(HostReply {
            plugin: caller.plugin.clone(),
            world: caller.world.clone().unwrap_or_default(),
            region: caller.region,
            ticket,
            bytes: Vec::new(),
        });
        services.profiles.submit(who, reply);
        Ok(Value::U64(ticket))
    })
}

/// What a call asks for. A name goes into the path of a request, so it is checked here.
fn who(function: &str, args: &[Value]) -> Result<Who, ContractError> {
    match (function, args) {
        ("by-name", [Value::Str(name)]) if valid_name(name) => Ok(Who::Name(name.clone())),
        ("by-name", [Value::Str(_)]) => Err(failed(
            "a player name is 1 to 16 ASCII letters, digits or `_`",
        )),
        ("by-uuid", [Value::Str(id)]) => Uuid::parse_str(id)
            .map(Who::Id)
            .map_err(|_| failed("that is not a UUID")),
        (f, _) => Err(bad(f)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_name_or_a_uuid_is_asked() {
        let ask = |f, text: &str| who(f, &[Value::Str(text.to_owned())]);
        assert!(ask("by-name", "Ann_1").is_ok());
        for wrong in ["", "../x", "a b", "seventeen_letters"] {
            assert!(ask("by-name", wrong).is_err(), "{wrong:?}");
        }
        assert!(ask("by-uuid", "069a79f444e94726a5befca90e38aaf5").is_ok());
        assert!(ask("by-uuid", "Ann").is_err());
    }
}

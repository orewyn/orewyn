//! The pre-generation runs for management clients.

use crate::kernel::StartArea;
use crate::kernel::pregen::control::EDGE;
use crate::kernel::tick::State;
use crate::model::{ManagementReply, PregenerationArea, PregenerationCall};

impl State {
    pub(super) fn manage_pregeneration(&mut self, call: PregenerationCall) -> ManagementReply {
        // A call can come before the first tick of the runs.
        self.read_runs();
        let done = match call {
            PregenerationCall::List => Ok(String::new()),
            PregenerationCall::Start { world, area } => self.start_asked(&world, area),
            PregenerationCall::Pause(world) => self.pause_pregeneration(&world),
            PregenerationCall::Resume(world) => self.resume_pregeneration(&world),
            PregenerationCall::Cancel(world) => self.cancel_pregeneration(&world),
        };
        match done {
            Ok(said) => {
                if !said.is_empty() {
                    tracing::info!(target: "orewyn::console", "{said}");
                }
                let runs = self.pregeneration.all.iter();
                ManagementReply::Pregeneration(runs.map(|(w, a)| a.row(w)).collect())
            }
            Err(why) => ManagementReply::Refused(why),
        }
    }

    fn start_asked(&mut self, world: &str, area: PregenerationArea) -> Result<String, String> {
        let area = match area {
            PregenerationArea::AroundSpawn(radius) => StartArea::AroundSpawn(radius),
            PregenerationArea::Around { x, z, radius } => {
                let [x, z] = [x, z].map(f64::from);
                if x.abs() > EDGE || z.abs() > EDGE {
                    return Err("That position is out of this world".to_owned());
                }
                StartArea::Around { x, z, radius }
            }
            PregenerationArea::Border => StartArea::Border,
        };
        let area = self.area_of(world, area)?;
        self.start_pregeneration(world, area)
    }
}

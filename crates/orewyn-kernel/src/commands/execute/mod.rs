//! `execute`: runs a command as others, at other places and only if something holds.

mod chain;
mod conditions;

pub(in crate::commands) use chain::command_of;
use chain::{axes, flatten};

use crate::kernel::commands::Heard;
use orewyn_shared::world::game_rules::MAX_COMMAND_FORKS;

use crate::model::command::{ArgKind, Invocation, Op, Step};

use super::Source;
use super::source::wrap;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The most that `max_command_forks` counts for, sixteen times its default: whatever the
/// rule says, one line costs the tick a bounded time and memory.
const CEILING: usize = 1 << 20;
/// What `if blocks`, which reads many blocks, takes of the budget.
const BLOCKS_COST: usize = 1024;

/// What is left of a line's budget of sources, of the `most` that `max_command_forks` gives.
struct Budget {
    left: usize,
    most: usize,
}

impl Budget {
    fn take(&mut self, cost: usize) -> Result<(), String> {
        self.left = self
            .left
            .checked_sub(cost)
            .ok_or_else(|| format!("Too many command forks (maximum {})", self.most))?;
        Ok(())
    }
}

impl State {
    /// The place of an entity: its world, position and rotation.
    pub(crate) fn place_of(&self, id: EntityId) -> Option<(String, [f64; 3], [f32; 2])> {
        if let Some(e) = self.entities.all.get(&id) {
            return Some((e.world().clone(), e.position, e.rotation));
        }
        if let Some(p) = self.activity.positions.get(&id) {
            let world = self.members.get(&id)?.clone();
            return Some((world, p.block(), [p.yaw, p.pitch]));
        }
        let chunked = self.chunked(id)?;
        Some((chunked.world, chunked.position, chunked.rotation))
    }

    /// Turns the source from its anchor towards a point.
    fn face(&self, by: &mut Source, to: [f64; 3]) {
        by.rotation = toward(self.anchor(by), to);
    }

    /// The sources that follow from one that passes a step that changes it.
    fn modify(&mut self, by: &Source, step: &Step) -> Result<Vec<Source>, String> {
        let one = |change: &dyn Fn(&mut Source)| {
            let mut next = by.clone();
            change(&mut next);
            Ok(vec![next])
        };
        match step.op {
            Op::Positioned => {
                let to = self
                    .vec3(by, step.arg("pos"), true)
                    .ok_or("Not a position")?;
                one(&|s| (s.position, s.eyes) = (to, false))
            }
            Op::Rotated => {
                let to = Self::rotation(by, step.arg("rotation")).ok_or("Not a rotation")?;
                one(&|s| s.rotation = to)
            }
            Op::Facing => {
                let to = self
                    .vec3(by, step.arg("pos"), true)
                    .ok_or("Not a position")?;
                let mut next = by.clone();
                self.face(&mut next, to);
                Ok(vec![next])
            }
            Op::Anchored => one(&|s| s.eyes = step.arg("anchor") == "eyes"),
            Op::Align => {
                let axes = axes(step.arg("axes"))?;
                one(&|s| {
                    for (v, aligned) in s.position.iter_mut().zip(axes) {
                        if aligned {
                            *v = v.floor();
                        }
                    }
                })
            }
            Op::In => self.enter(by, step.arg("dimension")).map(|s| vec![s]),
            _ => self.fan_out(by, step),
        }
    }

    /// A step with targets: one source for each of them.
    fn fan_out(&mut self, by: &Source, step: &Step) -> Result<Vec<Source>, String> {
        let found = self.find(by, &ArgKind::Entities, step.arg("targets"))?;
        let mut out = Vec::new();
        for target in found {
            let Some((world, position, rotation)) = self.place_of(target) else {
                continue;
            };
            let mut next = by.clone();
            next.heard = next.heard.max(Heard::NoFailures);
            match step.op {
                Op::As => next.executor = Some(target),
                Op::At => {
                    (next.world, next.position, next.rotation) = (world, position, rotation);
                }
                Op::PositionedAs => (next.position, next.eyes) = (position, false),
                Op::RotatedAs => next.rotation = rotation,
                Op::FacingEntity => {
                    let [x, y, z] = position;
                    let above = if step.arg("anchor") == "eyes" {
                        self.eye_height(target)
                    } else {
                        0.0
                    };
                    self.face(&mut next, [x, y + above, z]);
                }
                _ => {}
            }
            out.push(next);
        }
        Ok(out)
    }

    /// The sources that go on after one step. A condition that ends the line is answered.
    fn advance(
        &mut self,
        sources: Vec<Source>,
        step: &Step,
        end: bool,
        budget: &mut Budget,
    ) -> Result<Vec<Source>, String> {
        let cost = if step.op == Op::Blocks {
            BLOCKS_COST
        } else {
            1
        };
        let mut next = Vec::new();
        for source in sources {
            budget.take(cost)?;
            if step.op.is_condition() {
                if end {
                    self.answer_condition(&source, step);
                } else if self.passes_condition(&source, step) {
                    next.push(source);
                }
            } else {
                match self.modify(&source, step) {
                    Ok(found) => next.extend(found),
                    Err(why) => self.reply(&source, &why),
                }
            }
            // More than the budget can never be run.
            next.truncate(budget.most + 1);
        }
        Ok(next)
    }

    /// Runs the steps of a chain over the source, then its end.
    fn chain(&mut self, by: &Source, line: &str) -> Result<(), String> {
        let (steps, run) = flatten(line)?;
        // What is wrong with the command is told once, before anything runs.
        if let Some(command) = run {
            self.parse_command(by, command).map(drop)?;
        }
        let forks = self.rules_of(&by.world).int(MAX_COMMAND_FORKS);
        let most = usize::try_from(forks).unwrap_or(0).min(CEILING);
        let mut budget = Budget { left: most, most };
        let mut sources = vec![by.clone()];
        for (at, step) in steps.iter().enumerate() {
            let end = run.is_none() && at + 1 == steps.len();
            sources = self.advance(sources, step, end, &mut budget)?;
        }
        // Inside a function, each source that a line forks into is a command of its own, and
        // `if blocks` counts as the many that it costs.
        let forked = (budget.most - budget.left).saturating_sub(steps.len());
        if !self.charge_function(forked) {
            return Ok(());
        }
        if let Some(command) = run {
            // A `return run execute` that runs nothing has failed, as in vanilla.
            if sources.is_empty() {
                self.functions.outcome.get_or_insert(0);
            }
            for (at, source) in sources.into_iter().enumerate() {
                budget.take(1)?;
                if at > 0 && !self.charge_function(1) {
                    break;
                }
                // The sender is told why it did not run, unless the chain forked.
                let source = Source {
                    nested: true,
                    ..source
                };
                let _ = self.run_part(&source, command);
                // A `return` ends the function, and with it the sources that are left.
                if self.returned() {
                    break;
                }
            }
        }
        Ok(())
    }
}

pub(super) fn execute(st: &mut State, by: &Source, i: &Invocation) {
    let chain = i.arg("chain");
    let run = |st: &mut State| {
        if let Err(why) = st.chain(by, chain) {
            st.reply(by, &why);
        }
    };
    // All that one chain calls shares one budget.
    if chain.contains("function") {
        st.function_scope(by, run);
    } else {
        run(st);
    }
}

/// The `[yaw, pitch]` that looks from one point at another.
pub(crate) fn toward(from: [f64; 3], to: [f64; 3]) -> [f32; 2] {
    let [x, y, z] = [0, 1, 2].map(|i| to[i] - from[i]);
    let level = x.hypot(z);
    [
        wrap(z.atan2(x).to_degrees() - 90.0),
        wrap(-y.atan2(level).to_degrees()),
    ]
}

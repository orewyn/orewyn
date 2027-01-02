//! The job pool of `host:jobs`: threads that run a plugin's long calculations in a fresh copy
//! of its code, which sees no world
//! ([ADR-0355](../../../docs/adr/ADR-0355-jobs-run-plugin-code-beside-the-tick.md)).

use crate::plugin::logs::{self, Quote};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};

use crate::kernel::{
    Command, HostMessage, JOB_DONE_EVENT, JOB_INPUT_SENDER, PluginFault, TickInput,
};
use crate::model::{EdgeLink, HostReply};
use crate::plugin::host::later;
use orewyn_shared::world::images::{decode_rendered, encode_rendered};

use crate::plugin::host::cluster_serve::capped;
use crate::plugin::host::copy::{Copy, Shared};
use crate::plugin::host::linker::Files;

/// Threads that run jobs.
// ponytail: two for the whole instance; make it a config key when jobs queue up.
pub(crate) const THREADS: usize = 2;

/// Jobs that wait for a thread. Each holds its input.
const QUEUE: usize = 64;

/// Most bytes of the input of a job, and of its result: both are copied and recorded.
pub(crate) const MAX_BYTES: usize = 1024 * 1024;

/// One job, with the reply that waits for it.
pub(crate) struct Work {
    pub(crate) shared: Arc<Shared>,
    pub(crate) input: Vec<u8>,
    pub(crate) reply: HostReply,
    /// `host:vanilla-data`, `host:data-packs` and `host:structures/saved`, which a job reads
    /// besides the log, the telemetry and the cache.
    pub(crate) files: Files,
}

/// The way to the job threads. The default has none.
#[derive(Default)]
pub struct JobPool {
    jobs: Option<SyncSender<Work>>,
}

impl JobPool {
    /// Starts the threads; the results go to the kernel through `link`. They end when the
    /// pool is dropped.
    ///
    /// # Errors
    ///
    /// When a thread cannot start.
    pub fn new(link: &EdgeLink) -> std::io::Result<Self> {
        let (jobs, waiting) = sync_channel(QUEUE);
        let waiting = Arc::new(Mutex::new(waiting));
        for n in 0..THREADS {
            let (waiting, link) = (Arc::clone(&waiting), link.clone());
            crate::kernel::spawn_thread(&format!("orewyn-job-{n}"), move || {
                work(&waiting, &link);
            })?;
        }
        Ok(Self { jobs: Some(jobs) })
    }

    pub(crate) fn submit(&self, job: Work) -> Result<(), String> {
        match &self.jobs {
            Some(jobs) => jobs
                .try_send(job)
                .map_err(|_| "the job pool is busy".to_owned()),
            None => Ok(()),
        }
    }
}

fn work(waiting: &Mutex<Receiver<Work>>, link: &EdgeLink) {
    loop {
        // The lock is held only while this thread waits for its next job.
        let next = waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv();
        let Ok(job) = next else { return };
        let answer = run(&job).map_err(capped);
        if let Err(why) = &answer
            && let Some(why) = logs::quote(&job.reply.plugin, Quote::Fault, why)
        {
            tracing::warn!(
                plugin.id = %job.reply.plugin,
                exception.message = %why,
                "a job failed"
            );
        }
        let mut reply = Box::new(job.reply);
        reply.bytes = encode_rendered(&answer);
        later::deliver(reply, |reply| link.computed(reply));
    }
}

/// Runs one job: a copy that ran `init` only, with the job limits and no host, gets the input
/// as its one message and raises the result.
fn run(job: &Work) -> Result<Vec<u8>, String> {
    let code = &job.shared;
    let plugin = code.manifest.id.to_string();
    let pre = crate::plugin::host::linker::build_job(&code.engine, &code.component, &job.files)
        .and_then(|linker| linker.instantiate_pre(&code.component))
        .map_err(|e| format!("linking the job: {e}"))?;
    let shared = code.for_job(pre);
    let mut copy = Copy::unstarted(&shared)?;
    let input = TickInput {
        messages: vec![HostMessage {
            from: JOB_INPUT_SENDER.to_owned(),
            seq: job.reply.ticket,
            payload: job.input.clone(),
        }],
        ..TickInput::default()
    };
    let out = copy.tick(input).map_err(|fault| {
        if let PluginFault::Trap(why) = &fault {
            code.traps.add(why);
        }
        fault.to_string()
    })?;
    // What a refused decision left; the log lines of the job are out already.
    for command in out.commands {
        if let Command::Log { level, message } = command {
            logs::line(&plugin, level, &message);
        }
    }
    let mut raised = std::mem::take(&mut copy.store.data_mut().job_raised);
    let raised = raised
        .iter()
        .position(|(event, _)| event == JOB_DONE_EVENT)
        .map(|at| raised.swap_remove(at).1);
    let result = raised
        .and_then(|bytes| decode_rendered(&bytes))
        .ok_or_else(|| "the plugin has no job handler".to_owned())??;
    if result.len() > MAX_BYTES {
        return Err(format!("the result of a job is at most {MAX_BYTES} bytes"));
    }
    Ok(result)
}

//! The job pool of `host:jobs`: threads that run a plugin's long calculations in a fresh copy
//! of its code, which sees no world
//! ([ADR-0355](../../../docs/adr/ADR-0355-jobs-run-plugin-code-beside-the-tick.md)).

use crate::plugin::logs::{self, Quote};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use crate::kernel::{
    Command, HostMessage, JOB_DONE_EVENT, JOB_INPUT_SENDER, PluginFault, TickInput,
};
use crate::model::{EdgeLink, HostReply};
use orewyn_shared::world::images::{decode_rendered, encode_rendered};

use crate::plugin::host::copy::{Copy, Shared};
use crate::plugin::host::linker::Files;

/// Threads that run jobs.
// ponytail: two for the whole instance; make it a config key when jobs queue up.
pub(crate) const THREADS: usize = 2;

/// Jobs that wait for a thread. Each holds its input.
const QUEUE: usize = 64;

/// Most bytes of the input of a job, and of its result: both are copied and recorded.
pub(crate) const MAX_BYTES: usize = 1024 * 1024;

/// Most bytes of the error text of a job: it is logged and recorded.
const MAX_ERROR_BYTES: usize = 4096;

fn capped(mut text: String, max: usize) -> String {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}

/// One job, with the reply that waits for it.
pub(crate) struct Work {
    pub(crate) shared: Arc<Shared>,
    pub(crate) input: Vec<u8>,
    pub(crate) reply: HostReply,
    /// `host:vanilla-data` and `host:data-packs`, which a job reads besides the log, the
    /// telemetry and the cache.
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
        let answer = run(&job).map_err(|why| capped(why, MAX_ERROR_BYTES));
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
        // A plugin waits for the reply, so a full queue is tried again.
        while let Err(back) = link.computed(reply) {
            reply = back;
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Runs one job: a copy that ran `init` only, with the job limits and no host, gets the input
/// as its one message and raises the result.
fn run(job: &Work) -> Result<Vec<u8>, String> {
    let code = &job.shared;
    let plugin = code.manifest.id.to_string();
    let linker =
        crate::plugin::host::linker::build_job(&code.engine, &code.component, &plugin, &job.files)
            .map_err(|e| format!("linking the job: {e}"))?;
    let shared = code.for_job(linker);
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
    // A job changes nothing, so of its commands only the log lines and the result count.
    let mut raised = None;
    for command in out.commands {
        match command {
            Command::Log { level, message } => logs::line(&plugin, level, &message),
            Command::Raise { event, payload } if event == JOB_DONE_EVENT => raised = Some(payload),
            Command::Raise { .. } => {}
        }
    }
    let result = raised
        .and_then(|bytes| decode_rendered(&bytes))
        .ok_or_else(|| "the plugin has no job handler".to_owned())??;
    if result.len() > MAX_BYTES {
        return Err(format!("the result of a job is at most {MAX_BYTES} bytes"));
    }
    Ok(result)
}

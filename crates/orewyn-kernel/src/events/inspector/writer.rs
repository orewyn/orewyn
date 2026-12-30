//! The background thread that appends inspector lines to the file.

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use serde_json::json;

use super::line::Line;
use super::{FORMAT, InspectorSettings};

/// Starts the writer. `None` if the file cannot be opened.
pub(super) fn spawn(
    settings: &InspectorSettings,
    dropped: Arc<AtomicU64>,
    capacity: usize,
) -> Option<SyncSender<Line<Arc<str>>>> {
    let file = open(settings)?;
    let (tx, rx) = sync_channel::<Line<Arc<str>>>(capacity);
    let cap = settings.max_mib.saturating_mul(1 << 20);
    let spawned = crate::kernel::tick::pool::spawn_thread("orewyn-inspector", move || {
        write_lines(file, &rx, &dropped, cap);
    });
    match spawned {
        Ok(_) => Some(tx),
        Err(e) => {
            tracing::error!(exception.message = %e, "the inspector writer did not start");
            None
        }
    }
}

/// Opens the file to append to, in a folder that it creates. Logs why it cannot.
fn open(settings: &InspectorSettings) -> Option<File> {
    let dir = settings.path.parent().filter(|d| !d.as_os_str().is_empty());
    if let Some((dir, e)) = dir.and_then(|d| std::fs::create_dir_all(d).err().map(|e| (d, e))) {
        tracing::error!(
            file.path = %dir.display(),
            exception.message = %e,
            "the inspector cannot create its folder"
        );
        return None;
    }
    match OpenOptions::new()
        .create(true)
        .append(true)
        .open(&settings.path)
    {
        Ok(f) => Some(f),
        Err(e) => {
            tracing::error!(
                file.path = %settings.path.display(),
                exception.message = %e,
                "the inspector cannot open its file"
            );
            None
        }
    }
}

/// Appends the lines until every sender is gone, up to `cap` bytes, and says how many
/// were dropped.
fn write_lines(file: File, rx: &Receiver<Line<Arc<str>>>, dropped: &AtomicU64, cap: u64) {
    let mut out = BufWriter::new(file);
    let mut written = 0u64;
    let mut full = false;
    let mut reported = 0u64;
    while let Ok(first) = rx.recv() {
        for line in std::iter::once(first).chain(rx.try_iter()) {
            let text = line.json().to_string();
            if written + text.len() as u64 > cap {
                if !std::mem::replace(&mut full, true) {
                    tracing::warn!("the inspector file reached `max-mib`; it writes no more");
                }
                continue;
            }
            if writeln!(out, "{text}").is_ok() {
                written += text.len() as u64 + 1;
            }
        }
        let lost = dropped.load(Ordering::Relaxed);
        if lost > reported && !full {
            let _ = writeln!(out, "{}", json!({ "v": FORMAT, "dropped": lost }));
            reported = lost;
        }
        let _ = out.flush();
    }
    let _ = out.flush();
}

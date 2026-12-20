//! The background thread that appends inspector lines to the file.

use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};

use serde_json::{Value, json};

use super::{FORMAT, InspectorSettings};

/// Starts the writer. `None` if the file cannot be opened.
pub(super) fn spawn(
    settings: &InspectorSettings,
    dropped: Arc<AtomicU64>,
    capacity: usize,
) -> Option<SyncSender<Value>> {
    let dir = settings.path.parent().filter(|d| !d.as_os_str().is_empty());
    if let Some((dir, e)) = dir.and_then(|d| std::fs::create_dir_all(d).err().map(|e| (d, e))) {
        tracing::error!("the inspector cannot create {}: {e}", dir.display());
        return None;
    }
    let file = match OpenOptions::new()
        .create(true)
        .append(true)
        .open(&settings.path)
    {
        Ok(f) => f,
        Err(e) => {
            tracing::error!("the inspector cannot open {}: {e}", settings.path.display());
            return None;
        }
    };
    let (tx, rx) = sync_channel::<Value>(capacity);
    let cap = settings.max_mib.saturating_mul(1 << 20);
    let spawned = std::thread::Builder::new()
        .name("loam-inspector".to_owned())
        .spawn(move || {
            let mut out = BufWriter::new(file);
            let mut written = 0u64;
            let mut full = false;
            let mut reported = 0u64;
            while let Ok(first) = rx.recv() {
                for line in std::iter::once(first).chain(rx.try_iter()) {
                    let text = line.to_string();
                    if written + text.len() as u64 > cap {
                        if !std::mem::replace(&mut full, true) {
                            tracing::warn!(
                                "the inspector file reached `max-mib`; it writes no more"
                            );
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
        });
    match spawned {
        Ok(_) => Some(tx),
        Err(e) => {
            tracing::error!("the inspector writer did not start: {e}");
            None
        }
    }
}

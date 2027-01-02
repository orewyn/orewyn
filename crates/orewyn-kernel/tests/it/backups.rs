//! Backups as the management protocol asks for them, with a copy that the test ends.

use crate::common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::parts_full;
use orewyn_kernel::{EventSettings, Kernel};
use orewyn_model::model::access::Change;
use orewyn_model::model::backup::{BackupStore, Copying};
use orewyn_model::model::{
    EdgeLink, ManagementCall, ManagementReply, Notice, WorldSet, operations::Backups,
};
use tokio::sync::broadcast::Receiver;

/// A copy that ends when the test says so.
#[derive(Debug)]
struct Held(Arc<AtomicBool>);

impl Copying for Held {
    fn release(&mut self) {}

    fn is_done(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    fn wait(self: Box<Self>) -> Result<String, String> {
        Err("the disk is full".to_owned())
    }
}

#[derive(Debug)]
struct Store(Arc<AtomicBool>);

impl BackupStore for Store {
    fn worlds(&self) -> Vec<String> {
        Vec::new()
    }

    fn is_empty(&self) -> bool {
        false
    }

    fn interval(&self) -> u64 {
        0
    }

    fn start(self: Arc<Self>) -> Result<Box<dyn Copying>, String> {
        Ok(Box::new(Held(Arc::clone(&self.0))))
    }

    fn list(&self) -> Result<Vec<String>, String> {
        Ok(vec!["old".to_owned()])
    }
}

/// A kernel that backs up with `store`, and what it tells management clients.
fn start(store: Option<Arc<dyn BackupStore>>) -> (Kernel, EdgeLink, Receiver<Change>) {
    let (mut parts, link) =
        parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    parts.commands.backups = store;
    let notices = parts.commands.access.notices().subscribe();
    (Kernel::start(parts).unwrap(), link, notices)
}

/// The next notice about a backup.
async fn told(notices: &mut Receiver<Change>) -> Notice {
    loop {
        for notice in notices.recv().await.unwrap().iter() {
            if matches!(notice, Notice::BackupStarted | Notice::BackupEnded(_)) {
                return notice.clone();
            }
        }
    }
}

async fn backups(link: &EdgeLink) -> Backups {
    match link.manage(ManagementCall::Backups).await.unwrap() {
        ManagementReply::Backups(backups) => backups,
        other => panic!("not the backups: {other:?}"),
    }
}

#[tokio::test]
async fn a_second_backup_is_refused_and_a_failure_is_told() {
    let done = Arc::new(AtomicBool::new(false));
    let (kernel, link, mut notices) = start(Some(Arc::new(Store(Arc::clone(&done)))));
    let started = link.manage(ManagementCall::StartBackup).await.unwrap();
    assert_eq!(started, ManagementReply::Done(true));
    assert_eq!(told(&mut notices).await, Notice::BackupStarted);
    let again = link.manage(ManagementCall::StartBackup).await.unwrap();
    let why = ManagementReply::Refused("A backup runs already".to_owned());
    assert_eq!(again, why);
    let running = backups(&link).await;
    assert!(running.running && running.available, "{running:?}");
    assert_eq!(running.last, None);
    assert_eq!(*running.names, ["old".to_owned()]);

    done.store(true, Ordering::Relaxed);
    let failed = Err("the disk is full".to_owned());
    assert_eq!(
        told(&mut notices).await,
        Notice::BackupEnded(failed.clone())
    );
    let ended = backups(&link).await;
    assert!(!ended.running, "{ended:?}");
    assert_eq!(ended.last, Some(failed));
    kernel.shutdown();
}

#[tokio::test]
async fn an_instance_without_backups_refuses_to_start_one() {
    let (kernel, link, _) = start(None);
    let refused = link.manage(ManagementCall::StartBackup).await.unwrap();
    let why = "This instance makes no backups".to_owned();
    assert_eq!(refused, ManagementReply::Refused(why));
    assert!(!backups(&link).await.available);
    kernel.shutdown();
}

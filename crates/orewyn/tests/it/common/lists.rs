//! An instance whose access lists are in their own directory, with Ann as an
//! operator, and what the command tests do with its clients.

use std::path::PathBuf;
use std::time::Duration;

use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{LoginOutcome, Seen, TestClient};

use super::worlds::{heard, seen};

/// A directory with the four vanilla lists, where Ann is an operator.
pub struct Lists {
    dir: PathBuf,
}

impl Lists {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("orewyn-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lists = Self { dir };
        let ann = offline_uuid("Ann");
        lists.write(
            "ops.json",
            &format!(r#"[{{"uuid":"{ann}","name":"Ann","level":4}}]"#),
        );
        lists
    }

    pub fn path(&self, file: &str) -> String {
        self.dir.join(file).display().to_string()
    }

    pub fn write(&self, file: &str, text: &str) {
        std::fs::write(self.dir.join(file), text).unwrap();
    }

    pub fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.dir.join(file)).unwrap_or_default()
    }

    /// The config lines that point at the files.
    pub fn toml(&self) -> String {
        format!(
            "ops-file = {:?}\nwhitelist-file = {:?}\n\
             banned-players-file = {:?}\nbanned-ips-file = {:?}\n",
            self.path("ops.json"),
            self.path("whitelist.json"),
            self.path("banned-players.json"),
            self.path("banned-ips.json"),
        )
    }
}

impl Drop for Lists {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub fn offline(lists: &Lists, rest: &str) -> String {
    format!("online-mode = false\n{}{rest}", lists.toml())
}

/// Whether `stop` has run.
pub async fn stops(instance: &orewyn::instance::Instance) -> bool {
    let stats = instance.kernel_stats();
    tokio::time::timeout(Duration::from_millis(500), stats.stop_requested())
        .await
        .is_ok()
}

/// Runs a command and returns what the client sees of it.
pub async fn run(client: &mut TestClient, line: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    seen(client, 800).await
}

/// Runs a command and returns what the client sees until its answer, which says `words`.
pub async fn told(client: &mut TestClient, line: &str, words: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    heard(client, words).await
}

pub fn may(client: &TestClient, start: &str) -> bool {
    client.command_tree().iter().any(|l| l.starts_with(start))
}

/// The text of the disconnect that answers a login, if it is refused.
pub async fn refused(instance: &orewyn::instance::Instance, name: &str) -> Option<String> {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    match client.login(name, |_, _| {}).await.unwrap() {
        LoginOutcome::Disconnected(reason) => Some(reason.to_string()),
        LoginOutcome::Finished(_) => None,
    }
}

/// Reads until `done` holds for the client, such as for its command tree, or
/// [`PATIENCE`](super::movement::PATIENCE) runs out.
pub async fn until_tree(client: &mut TestClient, done: impl Fn(&TestClient) -> bool) {
    let deadline = tokio::time::Instant::now() + super::movement::PATIENCE;
    while !done(client) && tokio::time::Instant::now() < deadline {
        seen(client, 100).await;
    }
}

/// What the client is told after `line`, which may be long in coming.
pub async fn answer(client: &mut TestClient, line: &str) -> String {
    client.command(line).await.unwrap();
    loop {
        match client.next_seen(Duration::from_secs(20)).await.unwrap() {
            Some(Seen::Message(said)) => return said,
            Some(_) => {}
            None => panic!("no answer to {line}"),
        }
    }
}

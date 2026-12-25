//! The vanilla server opens a world that holds values of plugins and keeps its own data, the
//! values of items among it (ADR i0800). It runs when `OREWYN_VANILLA_JAVA` names a Java that
//! runs the server, which accepts the Minecraft EULA for this throwaway run; it needs the
//! server jar of `cargo xtask extract-data`.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use orewyn::net::auth::offline_uuid;
use orewyn::tools::testclient::TestClient;

use super::{ALL, say, start};

const PORT: u16 = 25_597;

struct Vanilla {
    child: Child,
    stdin: ChildStdin,
    log: Receiver<String>,
    marks: u32,
}

impl Vanilla {
    fn start(java: &str, dir: &Path) -> Self {
        let jar = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cache/server-26.4.1.jar");
        std::fs::write(dir.join("eula.txt"), "eula=true\n").unwrap();
        let properties = format!(
            "online-mode=false\nlevel-type=minecraft\\:flat\nserver-port={PORT}\n\
             view-distance=2\nsimulation-distance=2\nmax-tick-time=-1\nspawn-protection=0\nwhite-list=false\n"
        );
        std::fs::write(dir.join("server.properties"), properties).unwrap();
        let mut child = Command::new(java)
            .arg("-jar")
            .arg(jar)
            .arg("nogui")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (send, log) = channel();
        let out = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                let _ = send.send(line);
            }
        });
        let stdin = child.stdin.take().unwrap();
        let mut server = Self {
            child,
            stdin,
            log,
            marks: 0,
        };
        server.until("Done (");
        server
    }

    /// The log up to the next line that holds `mark`, without warnings or errors about data.
    fn until(&mut self, mark: &str) -> String {
        let mut seen = String::new();
        loop {
            let line = self
                .log
                .recv_timeout(Duration::from_mins(3))
                .unwrap_or_else(|e| panic!("no `{mark}` ({e}) after:\n{seen}"));
            let bad = line.contains("/ERROR]")
                || line.contains("/WARN]") && (line.contains("chunk") || line.contains("data"));
            assert!(!bad, "{line}");
            seen.push_str(&line);
            seen.push('\n');
            if line.contains(mark) {
                return seen;
            }
        }
    }

    fn reply(&mut self, command: &str) -> String {
        self.marks += 1;
        let mark = format!("orewyn-mark-{}", self.marks);
        writeln!(self.stdin, "{command}\nsay {mark}").unwrap();
        self.until(&mark)
    }

    fn stop(mut self) {
        writeln!(self.stdin, "save-all flush\nstop").unwrap();
        // The log closes when the server has saved and gone.
        for line in &self.log {
            assert!(!line.contains("/ERROR]"), "{line}");
        }
        assert!(self.child.wait().unwrap().success());
    }
}

impl Drop for Vanilla {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[tokio::test]
async fn vanilla_opens_a_world_with_values_and_keeps_its_own_data() {
    let Ok(java) = std::env::var("OREWYN_VANILLA_JAVA") else {
        eprintln!("vanilla not run: set OREWYN_VANILLA_JAVA to a Java 25 (accepts the EULA)");
        return;
    };
    let save = tempfile::tempdir().unwrap();
    let world = save.path().join("world");
    let ann_id = offline_uuid("Ann");
    let held = format!("4x[{ALL}]");
    let (instance, mut ann, _dir) = start(&world).await;
    instance.command("setblock 4 63 4 gold_block");
    ann.wait(500).await;
    for word in ["set", "stash", "espawn", "world", "gmark", "full"] {
        say(&mut ann, word).await;
    }
    say(&mut ann, &format!("pset {ann_id}")).await;
    assert_eq!(say(&mut ann, "stashed").await, held);
    drop(ann);
    instance.shutdown().await;

    let mut server = Vanilla::start(&java, save.path());
    server.reply("forceload add 0 0");
    std::thread::sleep(Duration::from_secs(5));
    let chest = server.reply("data get block 2 63 0");
    assert!(
        chest.contains("orewyn:data") && chest.contains("test:data/group"),
        "{chest}"
    );
    let gold = server.reply("execute if block 4 63 4 minecraft:gold_block");
    assert!(gold.contains("Test passed"), "{gold}");
    let stand = server.reply("execute if entity @e[type=minecraft:armor_stand]");
    assert!(stand.contains("Test passed"), "{stand}");
    // Vanilla reads a player when one joins, and saves it when it leaves.
    let address = ([127, 0, 0, 1], PORT).into();
    let mut client = TestClient::connect(address).await.unwrap();
    client.login("Ann", |_, _| {}).await.unwrap();
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    // The test client reads nothing more: orewyn's codec has no `custom_data` to receive.
    std::thread::sleep(Duration::from_secs(2));
    let pockets = server.reply("data get entity Ann Inventory");
    assert!(pockets.contains("orewyn:data"), "{pockets}");
    // A change makes vanilla write the chunk again.
    server.reply("setblock 5 63 5 minecraft:stone");
    drop(client);
    server.stop();

    let (instance, mut ann, _dir) = start(&world).await;
    assert_eq!(say(&mut ann, "stashed").await, held);
    assert_eq!(say(&mut ann, "holds").await, held);
    let values = say(&mut ann, "globe").await;
    assert_eq!(values, format!("world [{ALL}] open Some(1)"));
    // What vanilla does not know it drops when it saves the owner again, as documented.
    assert_eq!(
        say(&mut ann, "read").await,
        "chunk [] block [] open None shared false"
    );
    assert_eq!(
        say(&mut ann, "eread").await,
        "no entity 1 of test:data in this world"
    );
    let gone = say(&mut ann, &format!("pread {ann_id}")).await;
    assert_eq!(gone, "player [] open None");
    instance.shutdown().await;
}

//! Setup of the inventory tests: what the screens of a client hold.

use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, ContainerInput};
use orewyn::tools::testclient::{BookSeen, Dropped, Screen, Seen, Stack, TestClient};

use super::barrier::Heard;
use super::building::item;
use super::movement::PATIENCE;
use super::worlds::seen;

/// The window that a client was last told about, and the contents of its own inventory.
pub struct Player {
    /// The modifiers of each attribute that the client was told of.
    pub attributes: std::collections::BTreeMap<i32, Vec<f64>>,
    pub client: TestClient,
    pub own: Screen,
    pub open: Option<Screen>,
    pub opened: Option<(i32, i32)>,
    /// The title of the last screen that opened, as markup.
    pub title: String,
    /// The columns of chest and the mount of the last mount screen that opened.
    pub mounted: Option<(i32, i32)>,
    pub data: std::collections::BTreeMap<i16, i16>,
    /// The level and the points of the last experience bar.
    pub experience: Option<(i32, i32)>,
    /// Each time the sign editor opened: the sign, and whether on its front.
    pub editors: Vec<([i32; 3], bool)>,
    /// The lines shown above the hotbar.
    pub bar: Vec<String>,
    /// How many of each item or orb the client saw picked up.
    pub collected: Vec<i32>,
    /// The level events, such as the sound of an anvil.
    pub events: Vec<i32>,
    /// What the client was told about its recipe book.
    pub book: Vec<BookSeen>,
    pub heard: Heard,
    sequence: i32,
    /// The last use of a block that the instance says it has handled.
    acked: i32,
}

fn empty() -> Screen {
    Screen {
        window: 0,
        slots: Vec::new(),
        size: 46,
        cursor: None,
        components: Vec::new(),
    }
}

impl Player {
    pub fn new(mut client: TestClient) -> Self {
        client.recipe_book = true;
        Self {
            client,
            own: empty(),
            open: None,
            opened: None,
            title: String::new(),
            mounted: None,
            data: std::collections::BTreeMap::new(),
            experience: None,
            attributes: std::collections::BTreeMap::new(),
            editors: Vec::new(),
            bar: Vec::new(),
            collected: Vec::new(),
            events: Vec::new(),
            book: Vec::new(),
            heard: Heard::default(),
            sequence: 0,
            acked: 0,
        }
    }

    /// Takes in what arrives in the next `ms` milliseconds. Returns the chat messages.
    pub async fn wait(&mut self, ms: u64) -> Vec<String> {
        let read = async |c: &mut TestClient, time| c.seen_for(time).await;
        let arrived = super::clock::during(&mut self.client, ms, read).await;
        self.take(arrived)
    }

    /// Takes in what the client was shown, for a test that reads more of it than the
    /// player keeps. Returns the chat messages.
    pub fn take(&mut self, arrived: Vec<Seen>) -> Vec<String> {
        let mut messages = Vec::new();
        for event in arrived {
            match event {
                Seen::Screen(s) if s.window == 0 => self.own = s,
                Seen::Screen(s) => self.open = Some(s),
                Seen::ScreenOpened(window, menu, title) => {
                    self.title = title;
                    self.opened = Some((window, menu));
                    self.open = None;
                }
                Seen::MountScreenOpened(window, columns, mount) => {
                    self.opened = Some((window, -1));
                    self.mounted = Some((columns, mount));
                    self.open = None;
                }
                Seen::ScreenData(property, value) => {
                    self.data.insert(property, value);
                }
                Seen::Experience { level, total, .. } => self.experience = Some((level, total)),
                Seen::Attributes(a) => self.attributes.extend(a),
                Seen::Dropped(Dropped::Taken(_, _, amount)) => self.collected.push(amount),
                Seen::Message(m) => messages.push(m),
                Seen::ActionBar(m) => self.bar.push(m),
                Seen::Book(b) => self.book.push(b),
                Seen::LevelEvent(event, ..) => self.events.push(event),
                Seen::SignEditor(pos, front) => self.editors.push((pos, front)),
                Seen::BlockAck(sequence) => self.acked = sequence,
                other => self.heard.hear(other),
            }
        }
        messages
    }

    /// Takes in what arrives until `done` holds. For what the client is sure to be told: a
    /// busy machine or the first use of something can take longer than any fixed wait.
    pub async fn until(&mut self, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !done(self) {
            assert!(Instant::now() < deadline, "{:#?}", super::logs::lines());
            self.wait(100).await;
        }
    }

    /// Waits `ms` milliseconds in which `holds` must go on to hold, such as a slot that stays
    /// empty. There is nothing to wait for, so this wait is a fixed one.
    pub async fn stays(&mut self, ms: u64, holds: impl Fn(&Self) -> bool) {
        assert!(holds(self), "{:?} {:?}", self.own, self.open);
        for _ in 0..ms.div_ceil(100) {
            self.wait(100).await;
            assert!(holds(self), "{:?} {:?}", self.own, self.open);
        }
    }

    /// Whether the open container shows each of these slots so. It does not while none is open.
    pub fn shows(&self, slots: &[(usize, Option<Stack>)]) -> bool {
        let Some(screen) = &self.open else {
            return false;
        };
        slots.iter().all(|&(slot, want)| screen.at(slot) == want)
    }

    /// Waits until the open container shows each of these slots so.
    pub async fn until_shows(&mut self, slots: &[(usize, Option<Stack>)]) {
        let deadline = Instant::now() + PATIENCE;
        while !self.shows(slots) {
            let late = Instant::now() >= deadline;
            assert!(
                !late,
                "not {slots:?}: {:?} {:#?}",
                self.open,
                super::logs::lines()
            );
            self.wait(100).await;
        }
    }

    /// Waits until the instance has handled the use or dig of `sequence`, and returns the chat
    /// messages. The 300 ms more for what the same tick shows promise nothing: a caller that
    /// asserts anything but the acknowledgement waits for it, as with [`Player::until`].
    pub async fn until_acked(&mut self, sequence: i32) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut messages = Vec::new();
        while self.acked < sequence {
            assert!(Instant::now() < deadline, "{:#?}", super::logs::lines());
            messages.extend(self.wait(100).await);
        }
        messages.extend(self.wait(300).await);
        messages
    }

    /// The window of the open container.
    pub fn window(&self) -> i32 {
        self.opened.expect("a container is open").0
    }

    /// The contents of the open container screen.
    pub fn screen(&self) -> &Screen {
        self.open.as_ref().expect("a container is open")
    }

    pub async fn click(&mut self, window: i32, slot: i16, button: i8, input: ContainerInput) {
        self.client
            .click(window, slot, button, input)
            .await
            .unwrap();
    }

    /// A left click in the player's own window.
    pub async fn pick(&mut self, slot: i16) {
        self.click(0, slot, 0, ContainerInput::Pickup).await;
    }

    pub async fn use_on(&mut self, at: [i32; 3]) {
        self.use_side(at, BlockFace::Up, 1.0).await;
    }

    /// A click on the middle of a face, `height` above the bottom of the block. Returns once
    /// the use is acknowledged. A screen, a slot or a message that it causes may come later:
    /// the caller waits for it with [`Player::until`] or [`Player::until_shows`].
    pub async fn use_side(&mut self, at: [i32; 3], face: BlockFace, height: f32) {
        self.sequence += 1;
        self.client
            .use_item_on_at(at, face, height, self.sequence)
            .await
            .unwrap();
        // The tick that handles the use can take long, as the first fill of a loot chest does.
        self.until(|p| p.acked >= p.sequence).await;
        // A screen that plugins decide on opens a tick after the acknowledgement.
        self.wait(300).await;
    }

    /// Closes the open container screen. The instance sends nothing back for that, so the
    /// caller waits for what the close must cause before it asserts it.
    pub async fn close(&mut self) {
        let window = self.window();
        self.client.close_window(window).await.unwrap();
        self.opened = None;
        self.open = None;
        self.wait(300).await;
    }
}

/// `count` of an item without damage.
#[allow(clippy::unnecessary_wraps, reason = "compared with what a slot holds")]
pub fn some(name: &str, count: i32) -> Option<Stack> {
    Some(Stack {
        item: item(name),
        count,
        damage: 0,
    })
}

/// Gives a player with nothing an elytra, which it puts on with a shift click.
pub async fn wear_elytra(instance: &Instance, client: &mut TestClient, name: &str) {
    instance.command(&format!("give {name} elytra"));
    seen(client, 300).await;
    client
        .click(0, 36, 0, ContainerInput::QuickMove)
        .await
        .unwrap();
    seen(client, 300).await;
}

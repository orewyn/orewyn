//! Setup of the inventory tests: what the screens of a client hold.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test setup fails loudly; each test file uses some helpers"
)]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, ContainerInput};
use orewyn::tools::testclient::{BookSeen, Dropped, Screen, Seen, Stack, TestClient};

use super::building::item;
use super::worlds::seen;

/// The window that a client was last told about, and the contents of its own inventory.
pub struct Player {
    pub client: TestClient,
    pub own: Screen,
    pub open: Option<Screen>,
    pub opened: Option<(i32, i32)>,
    pub data: std::collections::BTreeMap<i16, i16>,
    /// The level and the points of the last experience bar.
    pub experience: Option<(i32, i32)>,
    /// How many of each item or orb the client saw picked up.
    pub collected: Vec<i32>,
    /// What the client was told about its recipe book.
    pub book: Vec<BookSeen>,
    sequence: i32,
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
    pub fn new(client: TestClient) -> Self {
        Self {
            client,
            own: empty(),
            open: None,
            opened: None,
            data: std::collections::BTreeMap::new(),
            experience: None,
            collected: Vec::new(),
            book: Vec::new(),
            sequence: 0,
        }
    }

    /// Takes in what arrives in the next `ms` milliseconds. Returns the chat messages.
    pub async fn wait(&mut self, ms: u64) -> Vec<String> {
        let mut messages = Vec::new();
        for event in seen(&mut self.client, ms).await {
            match event {
                Seen::Screen(s) if s.window == 0 => self.own = s,
                Seen::Screen(s) => self.open = Some(s),
                Seen::ScreenOpened { window, menu } => {
                    self.opened = Some((window, menu));
                    self.open = None;
                }
                Seen::ScreenData(property, value) => {
                    self.data.insert(property, value);
                }
                Seen::Experience { level, total, .. } => self.experience = Some((level, total)),
                Seen::Dropped(Dropped::Taken(_, _, amount)) => self.collected.push(amount),
                Seen::Message(m) => messages.push(m),
                Seen::Book(b) => self.book.push(b),
                _ => {}
            }
        }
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
        self.sequence += 1;
        self.client
            .use_item_on(at, BlockFace::Up, self.sequence)
            .await
            .unwrap();
        self.wait(300).await;
    }

    /// Closes the open container screen.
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

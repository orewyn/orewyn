//! The books that open on a client, and the sign editor that a plugin opens
//! ([ADR-0377](../../../docs/adr/ADR-0377-books-and-sign-editors-with-nothing-in-the-world.md)).
//! The editor's sign is a fake block that only that player sees, so the world stays as it is.

use orewyn_shared::world::spawning::SpawnView;

use crate::model::{
    BlockScreen, BookView, ClientAction, Fake, FakeSign, GameMode, Hand, PlayerCommand, SignAnswer, SignSide,
    Text,
};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::FakeChange;

/// The layer of the fakes that hold an editor's sign; no plugin has this ID.
const LAYER: &str = "orewyn:sign-editor";
/// How far below the player's feet the sign is: out of sight, and within the reach that
/// keeps the editor open.
const BELOW: i32 = 4;
/// The places of the signs of editors that replace one another: the client still sends the
/// lines of the editor that it closes for the new one, which must not answer the new one.
const PLACES: u8 = 4;

/// The sign editor that a plugin has open on a client.
#[derive(Debug, Clone)]
pub(crate) struct Editor {
    plugin: String,
    number: u32,
    world: String,
    pos: [i32; 3],
    /// Which of [`PLACES`] places the sign is in.
    place: u8,
}

impl State {
    /// Shows the pages as a book in the player's hand, for as long as it takes to open.
    pub(crate) fn open_book(&mut self, player: EntityId, pages: Vec<Text>) {
        // The client swaps screens without closing what is open.
        self.close_screen(player, true);
        let inventory = self.inventory(player);
        let slot = inventory.selected;
        let held = inventory.in_hand(Hand::Main, slot).cloned();
        let view = BookView { pages, slot, held };
        self.send_command(player, PlayerCommand::OpenBook(Box::new(view)));
    }

    /// Opens the written book in `hand`, which the client does not do by itself. Returns
    /// whether there is one. A spectator uses nothing, as in vanilla.
    pub(crate) fn read_held_book(&mut self, player: EntityId, hand: Hand, hotbar: u8) -> bool {
        let spectates = self.game_mode(player) == GameMode::Spectator;
        let held = self.inventory(player).in_hand(hand, hotbar);
        let Some(book) = held.filter(|i| !spectates && i.kind.name == "minecraft:written_book")
        else {
            return false;
        };
        let (item, book) = (book.kind.name.clone(), book.clone());
        self.resolve_held_book(player, (hand, hotbar), &book);
        self.send_command(player, PlayerCommand::ReadBook(hand));
        self.used(player, &item);
        true
    }

    /// Puts a sign below the player that only its client has, and opens the editor on it.
    pub(crate) fn open_virtual_editor(
        &mut self,
        player: EntityId,
        plugin: String,
        number: u32,
        lines: [Text; 4],
    ) {
        let Some((world, mut pos, state)) = self.editor_place(player) else {
            return;
        };
        self.close_screen(player, true);
        let old = self.close_virtual_editor(player);
        let place = old.map_or(0, |e| (e.place + 1) % PLACES);
        pos[0] += i32::from(place);
        let side = SignSide {
            lines,
            color: "black".to_owned(),
            glowing: false,
        };
        let sign = FakeSign {
            hanging: false,
            sides: [side.clone(), side],
        };
        let fake = Fake {
            state,
            sign: Some(Box::new(sign)),
        };
        self.fakes
            .apply(player, LAYER, FakeChange::Set(vec![(pos, fake)]));
        let editor = Editor {
            plugin,
            number,
            world,
            pos,
            place,
        };
        self.fakes.editors.insert(player, editor);
        self.tell_fakes();
        let screen = BlockScreen::SignEditor { pos, front: true };
        self.send_command(player, PlayerCommand::BlockScreen(screen));
    }

    /// The world of the player, the position of the sign and its block state.
    fn editor_place(&self, player: EntityId) -> Option<(String, [i32; 3], u32)> {
        let world = self.members.get(&player)?.clone();
        let at = self.activity.positions.get(&player)?;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a position in a world fits an i32"
        )]
        let [x, y, z] = [at.x, at.y, at.z].map(|v| v.floor() as i32);
        let chunks = self.chunks.get(&world)?;
        let (floor, top) = (chunks.min_y(), chunks.max_y());
        let below = y.saturating_sub(BELOW);
        let y = if below >= floor {
            below
        } else {
            y.saturating_add(BELOW)
        };
        // A player far outside the world gets the sign at its edge.
        let y = y.clamp(floor, top);
        let state = self.worlds.state_id("minecraft:oak_sign").ok()?;
        Some((world, [x, y, z], state))
    }

    /// Takes the sign of the player's editor away.
    fn close_virtual_editor(&mut self, player: EntityId) -> Option<Editor> {
        let editor = self.fakes.editors.remove(&player)?;
        self.fakes
            .apply(player, LAYER, FakeChange::Clear(vec![editor.pos]));
        self.tell_fakes();
        Some(editor)
    }

    /// The action as it is, or the answer to a plugin's editor if it is the text of one. The
    /// text of any other sign stays a sign's.
    pub(crate) fn sign_answer(&mut self, player: EntityId, action: ClientAction) -> ClientAction {
        let ClientAction::SignText(sent) = &action else {
            return action;
        };
        let open = self
            .fakes
            .editors
            .get(&player)
            .is_some_and(|e| e.pos == sent.pos && self.members.get(&player) == Some(&e.world));
        if !open {
            return action;
        }
        let lines = sent.lines.clone();
        match self.close_virtual_editor(player) {
            Some(editor) => ClientAction::SignAnswer(Box::new(SignAnswer {
                plugin: editor.plugin,
                editor: editor.number,
                lines,
            })),
            None => action,
        }
    }
}

//! What players do with signs, and how a sign's block entity is read and changed.

/// The lines of one face, top first.
pub type SignLines = [String; 4];

/// The text that a client's sign editor sends.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SignSubmit {
    /// The sign.
    pub pos: [i32; 3],
    /// Whether it is the front face.
    pub front: bool,
    /// What was typed.
    pub lines: SignLines,
}

/// What the kernel asks of a sign's block entity before a player acts on it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SignState {
    /// Waxed with honeycomb: nothing changes it any more.
    pub waxed: bool,
    /// The front, then the back.
    pub faces: [SignFace; 2],
}

/// One face of a sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignFace {
    /// Some line says something.
    pub written: bool,
    /// Every line is plain text, which the editor can change.
    pub editable: bool,
}

impl Default for SignFace {
    fn default() -> Self {
        Self {
            written: false,
            editable: true,
        }
    }
}

/// One change of a sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignEdit {
    /// New lines for a face; each keeps the style of the line it replaces.
    Lines {
        /// Whether it is the front face.
        front: bool,
        /// The plain text.
        lines: SignLines,
    },
    /// A dye colours the letters of a face.
    Dye {
        /// Whether it is the front face.
        front: bool,
        /// The dye's name, such as `light_blue`.
        color: String,
    },
    /// A glow ink sac makes a face glow, an ink sac ends it.
    Glow {
        /// Whether it is the front face.
        front: bool,
        /// Whether the letters glow from now on.
        on: bool,
    },
    /// Honeycomb.
    Wax,
}

/// What a click on one face of a sign runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignClicks {
    /// The click events of the lines, top first.
    pub clicks: Vec<SignClick>,
    /// The sign's `allow_op_features`: without it nothing happens.
    pub allowed: bool,
}

/// One click event of a line that a sign acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignClick {
    /// `run_command`: the command line.
    Command(String),
    /// `show_dialog` with the ID of a registry dialog.
    Dialog(String),
    /// `show_dialog` with a dialog written in the sign, as encoded NBT.
    InlineDialog(Vec<u8>),
    /// `custom`: an ID of a data pack or plugin, and its payload as SNBT.
    Custom {
        /// The `namespace:path`.
        id: String,
        /// What it carries.
        payload: Option<String>,
    },
}

/// Reads and changes the NBT of a sign's block entity.
pub trait SignFormat {
    /// What the block entity `nbt` says; empty is a blank sign.
    fn sign_state(&self, nbt: &[u8]) -> SignState;

    /// What a click on a face of the block entity `nbt` runs.
    fn sign_clicks(&self, nbt: &[u8], front: bool) -> SignClicks;

    /// The block entity `old` (empty for none) of the type `block_entity` after `edit`;
    /// `None` if nothing changes.
    fn edit_sign(&self, old: &[u8], block_entity: &str, edit: &SignEdit) -> Option<Vec<u8>>;
}

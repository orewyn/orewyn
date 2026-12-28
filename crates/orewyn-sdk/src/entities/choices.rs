//! The choices among the values of a display.

/// Which way a display turns to face the viewer.
// closed: these are the four ways to follow the viewer on two axes or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Billboard {
    /// It keeps the entity's rotation.
    Fixed = 0,
    /// It turns about the vertical axis.
    Vertical = 1,
    /// It tilts about the horizontal axis.
    Horizontal = 2,
    /// It always faces the viewer.
    Center = 3,
}

/// How an item display holds its item: one of the transforms of the item's model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ItemContext {
    /// The model as it is.
    None = 0,
    /// In the left hand, seen by others.
    ThirdPersonLeftHand = 1,
    /// In the right hand, seen by others.
    ThirdPersonRightHand = 2,
    /// In the left hand, seen by its holder.
    FirstPersonLeftHand = 3,
    /// In the right hand, seen by its holder.
    FirstPersonRightHand = 4,
    /// On a head.
    Head = 5,
    /// In an inventory slot.
    Gui = 6,
    /// Dropped.
    Ground = 7,
    /// In an item frame.
    Fixed = 8,
    /// On a shelf.
    OnShelf = 9,
}

/// Where the lines of a text display start.
// closed: a line starts in the middle, at the left or at the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlignment {
    /// In the middle.
    Center = 0,
    /// At the left.
    Left = 8,
    /// At the right.
    Right = 16,
}

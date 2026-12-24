//! What single block entities keep beside their stacks.

/// The powers of a beacon and the levels of its pyramid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BeaconData {
    /// The complete layers of the pyramid, 0 to 4.
    pub levels: u8,
    /// The first power.
    pub primary: Option<crate::model::Effect>,
    /// The second power, of a full pyramid.
    pub secondary: Option<crate::model::Effect>,
}

/// Where the book of a lectern is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LecternData {
    /// The page that shows, from 0.
    pub page: u16,
    /// How many pages the book has. Reading fills it in; writing ignores it.
    pub pages: u16,
}

impl super::ContainerData {
    /// Opens the book of a lectern on `page`, kept within it. Returns whether that turned it.
    pub fn turn_to(&mut self, page: i32) -> bool {
        let last = i32::from(self.lectern.pages.saturating_sub(1));
        let page = u16::try_from(page.clamp(0, last)).unwrap_or(0);
        let turns = page != self.lectern.page;
        self.lectern.page = page;
        turns
    }
}

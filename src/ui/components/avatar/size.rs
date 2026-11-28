//! The only thing callers vary when they ask for an avatar.

/// Where the avatar sits; each place maps to one pixel size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// Account switcher in the sidebar header (name and address sit beside it).
    Header,

    /// Message list rows and account rows in dialogs.
    Row,

    /// Reader message cards, collapsed and expanded.
    Card,
}

impl Size {
    pub const fn pixels(self) -> i32 {
        match self {
            Size::Header | Size::Row => 28,
            Size::Card => 32,
        }
    }
}

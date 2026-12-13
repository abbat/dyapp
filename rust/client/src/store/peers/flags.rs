//! Fixed SQL columns for local peer flags.

pub(super) enum PeerFlag {
    Blocked,
    Muted,
    Favorite,
    NewDevice,
}

impl PeerFlag {
    pub(super) const fn column(self) -> &'static str {
        match self {
            Self::Blocked => "blocked",
            Self::Muted => "muted",
            Self::Favorite => "favorite",
            Self::NewDevice => "new_device",
        }
    }
}

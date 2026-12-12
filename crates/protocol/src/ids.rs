// <wtl> project: orca | file: crates/protocol/src/ids.rs | author: watchthelight </wtl>
//! Identifiers. All of them are opaque: nothing is encoded in them and nothing sorts by them.

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! uuid_id {
    ($name:ident, $what:literal) => {
        #[doc = $what]
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            /// A fresh random identifier.
            pub fn random() -> Self {
                Self(Uuid::new_v4())
            }

            /// A fixed identifier, for tests and fixtures.
            pub const fn from_u128(value: u128) -> Self {
                Self(Uuid::from_u128(value))
            }

            /// The sixteen bytes of the identifier.
            pub const fn as_bytes(&self) -> &[u8; 16] {
                self.0.as_bytes()
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!(stringify!($name), "({})"), self.0)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

uuid_id!(PodId, "Identifies one Pod. Random, made by the host when the Pod is created.");
uuid_id!(ItemId, "Identifies one queue item. Chosen by whoever adds the item, never reused.");
uuid_id!(OpId, "Identifies one intent. Chosen by whoever sends it, never reused.");

/// One of the two seats in a Pod.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub enum ParticipantId {
    /// The person who created the Pod. On the wire: 0.
    Host,
    /// The person who joined. On the wire: 1.
    Guest,
}

impl ParticipantId {
    /// The other seat.
    pub const fn other(self) -> Self {
        match self {
            Self::Host => Self::Guest,
            Self::Guest => Self::Host,
        }
    }
}

impl From<ParticipantId> for u8 {
    fn from(id: ParticipantId) -> Self {
        match id {
            ParticipantId::Host => 0,
            ParticipantId::Guest => 1,
        }
    }
}

impl TryFrom<u8> for ParticipantId {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Host),
            1 => Ok(Self::Guest),
            other => Err(format!("a Pod has seats 0 and 1, not {other}")),
        }
    }
}

/// One value for each seat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerPeer<T> {
    /// The host's value.
    pub host: T,
    /// The guest's value.
    pub guest: T,
}

impl<T> PerPeer<T> {
    /// The same value for both seats.
    pub fn both(value: T) -> Self
    where
        T: Clone,
    {
        Self { host: value.clone(), guest: value }
    }

    /// The value for one seat.
    pub const fn get(&self, who: ParticipantId) -> &T {
        match who {
            ParticipantId::Host => &self.host,
            ParticipantId::Guest => &self.guest,
        }
    }

    /// The value for one seat, to change it.
    pub const fn get_mut(&mut self, who: ParticipantId) -> &mut T {
        match who {
            ParticipantId::Host => &mut self.host,
            ParticipantId::Guest => &mut self.guest,
        }
    }
}

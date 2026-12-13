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

/// One of the three seats in a Pod (docs/decisions/0013-three-person-pods.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub enum ParticipantId {
    /// The person who created the Pod. On the wire: 0.
    Host,
    /// The first person who joined. On the wire: 1.
    Guest,
    /// The second person who joined. On the wire: 2.
    SecondGuest,
}

impl ParticipantId {
    /// Every seat, the host first.
    pub const ALL: [Self; 3] = [Self::Host, Self::Guest, Self::SecondGuest];
    /// The seats a guest can have.
    pub const GUESTS: [Self; 2] = [Self::Guest, Self::SecondGuest];

    /// The seat's place in a [`PerPeer`].
    pub const fn index(self) -> usize {
        match self {
            Self::Host => 0,
            Self::Guest => 1,
            Self::SecondGuest => 2,
        }
    }

    /// Whether this is a guest's seat.
    pub const fn is_guest(self) -> bool {
        !matches!(self, Self::Host)
    }
}

impl From<ParticipantId> for u8 {
    fn from(id: ParticipantId) -> Self {
        match id {
            ParticipantId::Host => 0,
            ParticipantId::Guest => 1,
            ParticipantId::SecondGuest => 2,
        }
    }
}

impl TryFrom<u8> for ParticipantId {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Host),
            1 => Ok(Self::Guest),
            2 => Ok(Self::SecondGuest),
            other => Err(format!("a Pod has seats 0, 1 and 2, not {other}")),
        }
    }
}

/// One value for each seat, in the order of [`ParticipantId::ALL`]. On the wire an array of
/// three. A seat nobody holds carries whatever its value was set to, the default at first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PerPeer<T>(pub [T; 3]);

impl<T> PerPeer<T> {
    /// The same value for every seat.
    pub fn both(value: T) -> Self
    where
        T: Clone,
    {
        Self([value.clone(), value.clone(), value])
    }

    /// The value for one seat.
    pub const fn get(&self, who: ParticipantId) -> &T {
        &self.0[who.index()]
    }

    /// The value for one seat, to change it.
    pub const fn get_mut(&mut self, who: ParticipantId) -> &mut T {
        &mut self.0[who.index()]
    }

    /// Every seat with its value, the host first.
    pub fn iter(&self) -> impl Iterator<Item = (ParticipantId, &T)> {
        ParticipantId::ALL.into_iter().zip(self.0.iter())
    }
}

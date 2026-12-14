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

/// One of the seats in a Pod: the host's, numbered 0 on the wire, and up to seven guests', 1 to
/// 7, in the order they first took a seat (docs/decisions/0013-three-person-pods.md and
/// docs/decisions/0019-eight-person-pods.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct ParticipantId(u8);

/// How many people a Pod holds, the host included.
pub const SEATS: usize = 8;

impl ParticipantId {
    /// The person who created the Pod.
    pub const HOST: Self = Self(0);
    /// The first guest's seat.
    pub const GUEST: Self = Self(1);
    /// The second guest's seat.
    pub const SECOND_GUEST: Self = Self(2);
    /// Every seat, the host first.
    pub const ALL: [Self; SEATS] = {
        let mut all = [Self(0); SEATS];
        let mut at = 0;
        while at < SEATS {
            all[at] = Self(at as u8);
            at += 1;
        }
        all
    };
    /// The seats a guest can have, in the order they are given out.
    pub const GUESTS: [Self; SEATS - 1] = {
        let mut guests = [Self(1); SEATS - 1];
        let mut at = 0;
        while at < SEATS - 1 {
            guests[at] = Self(at as u8 + 1);
            at += 1;
        }
        guests
    };

    /// The seat's place in a [`PerPeer`].
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Whether this is a guest's seat.
    pub const fn is_guest(self) -> bool {
        self.0 != 0
    }
}

impl From<ParticipantId> for u8 {
    fn from(id: ParticipantId) -> Self {
        id.0
    }
}

impl TryFrom<u8> for ParticipantId {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if usize::from(value) < SEATS {
            Ok(Self(value))
        } else {
            Err(format!("a Pod has seats 0 to {}, not {value}", SEATS - 1))
        }
    }
}

/// One value for each seat, in the order of [`ParticipantId::ALL`]. On the wire an array of
/// [`SEATS`]. A seat nobody holds carries whatever its value was set to, the default at first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PerPeer<T>(pub [T; SEATS]);

impl<T: Default> Default for PerPeer<T> {
    fn default() -> Self {
        Self(std::array::from_fn(|_| T::default()))
    }
}

impl<T> PerPeer<T> {
    /// The same value for every seat.
    pub fn both(value: T) -> Self
    where
        T: Clone,
    {
        Self(std::array::from_fn(|_| value.clone()))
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

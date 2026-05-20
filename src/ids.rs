//! Id newtypes. Strongly typed to prevent mixing kinds of ids on the wire.

use core::fmt;
use serde::{Deserialize, Serialize};
use ulid::Ulid;

macro_rules! ulid_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Ulid);

        impl $name {
            pub fn new() -> Self {
                Self(Ulid::new())
            }
            pub fn from_ulid(u: Ulid) -> Self {
                Self(u)
            }
            pub fn into_ulid(self) -> Ulid {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }
    };
}

ulid_id!(
    /// Identifier for a server-originated event tracked in `device_events`.
    EventId
);
ulid_id!(
    /// Identifier for a device.
    DeviceId
);
ulid_id!(
    /// Identifier for an image record (one row per preprocessed asset).
    ImageId
);
ulid_id!(
    /// Identifier for a user.
    UserId
);
ulid_id!(
    /// Identifier for a project (a user's collection of devices).
    ProjectId
);

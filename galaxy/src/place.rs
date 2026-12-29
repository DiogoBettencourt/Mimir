//! A star system or one of its planets, as text that fits in a web address or a database.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

use crate::address::Address;

/// Something that a player can point at, such as `6M3K-9TQ2-041C` for a system and
/// `6M3K-9TQ2-041C.3` for its third planet from the star.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub system: Address,
    /// Counts from 1.
    pub planet: Option<u8>,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.system.fmt(f)?;
        match self.planet {
            Some(planet) => write!(f, ".{planet}"),
            None => Ok(()),
        }
    }
}

impl FromStr for Place {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (system, planet) = match text.split_once('.') {
            Some((system, planet)) => {
                let planet = planet.parse().ok().filter(|planet| *planet > 0);
                (system, Some(planet.ok_or("This planet does not exist.")?))
            }
            None => (text, None),
        };
        let system = system.parse()?;
        Ok(Self { system, planet })
    }
}

macro_rules! as_text {
    ($type:ty) => {
        impl Serialize for $type {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $type {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                text.parse().map_err(D::Error::custom)
            }
        }
    };
}

as_text!(Place);
as_text!(Address);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_can_be_written_down_and_read_again() {
        for text in ["0000-0000-0000", "0000-0000-0000.1", "0000-0000-0002.12"] {
            let place: Place = text.parse().unwrap();
            assert_eq!(place.to_string(), text);
            let json = serde_json::to_string(&place).unwrap();
            assert_eq!(serde_json::from_str::<Place>(&json).unwrap(), place);
        }
        for wrong in ["", "0000-0000-0000.0", "0000-0000-0000.", "0000.1"] {
            assert!(wrong.parse::<Place>().is_err(), "{wrong}");
        }
    }
}

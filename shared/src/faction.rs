use crate::team::checked_name;
use serde::{Deserialize, Serialize};

/// What kill teams fight for. Players hold planets, and factions only have a part in the story.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Faction {
    pub id: String,
    /// All campaigns of the War have it.
    pub war_id: String,
    pub name: String,
    /// As in CSS: `#rrggbb`.
    pub colour: String,
    pub sign: Sign,
    /// The ID of the picture that shows instead of the sign, if it has one.
    #[serde(default)]
    pub icon: Option<String>,
}

/// The signs that a faction can have, so that colour alone never tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    Flame,
    Lantern,
    Cog,
    Thorns,
    Moon,
    Sword,
    Eye,
    Tower,
}

impl Sign {
    pub const ALL: [Self; 8] = [
        Self::Flame,
        Self::Lantern,
        Self::Cog,
        Self::Thorns,
        Self::Moon,
        Self::Sword,
        Self::Eye,
        Self::Tower,
    ];

    /// For players to read.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Flame => "Flame",
            Self::Lantern => "Lantern",
            Self::Cog => "Cog",
            Self::Thorns => "Thorns",
            Self::Moon => "Moon",
            Self::Sword => "Sword",
            Self::Eye => "Eye",
            Self::Tower => "Tower",
        }
    }
}

/// What players decide about a faction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionEdit {
    pub name: String,
    pub colour: String,
    pub sign: Sign,
    #[serde(default)]
    pub icon: Option<String>,
}

/// How many pixels a side of an icon can have. It is a square.
pub const ICON_SIDE: u32 = 256;

impl FactionEdit {
    /// The edit without spaces around the name, or what is wrong with it, for the player to read.
    /// Whether the icon exists is for the server to find out.
    pub fn checked(self) -> Result<Self, &'static str> {
        let colour = self.colour.to_ascii_lowercase();
        let light = brightness(&colour).ok_or("Choose a colour, such as #58b2ff.")?;
        // At least three times as light as the ground of the app, which is what large signs need.
        if (light + 0.05) / (GROUND + 0.05) < 3.0 {
            return Err(
                "This colour is too dark to see on the black of the app. Choose a lighter one.",
            );
        }
        Ok(Self {
            name: checked_name(&self.name)?,
            colour,
            sign: self.sign,
            icon: self.icon,
        })
    }
}

/// How bright the ground of the app is, which is `#0b0a0a`.
const GROUND: f64 = 0.0031;

/// How bright a colour such as `#rrggbb` looks, from 0 to 1, as the web's rules for contrast say.
fn brightness(colour: &str) -> Option<f64> {
    let digits = colour.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let part = |start: usize| {
        let value = u8::from_str_radix(&digits[start..start + 2], 16).ok()?;
        let value = f64::from(value) / 255.0;
        Some(match value <= 0.04045 {
            true => value / 12.92,
            false => ((value + 0.055) / 1.055).powf(2.4),
        })
    };
    Some(0.2126 * part(0)? + 0.7152 * part(2)? + 0.0722 * part(4)?)
}

/// The names, colours and signs of the factions that a War starts with.
const STARTERS: [(&str, &str, Sign); 4] = [
    ("Ashen Concord", "#ffa42e", Sign::Flame),
    ("Lantern Host", "#58b2ff", Sign::Lantern),
    ("Rust Synod", "#ff5f50", Sign::Cog),
    ("Thornborn", "#83da5c", Sign::Thorns),
];

/// The factions for a new War. Each gets an ID from `new_id`.
pub fn starter_factions<E>(
    war_id: &str,
    mut new_id: impl FnMut() -> Result<String, E>,
) -> Result<Vec<Faction>, E> {
    let factions = STARTERS.into_iter().map(|(name, colour, sign)| {
        Ok(Faction {
            id: new_id()?,
            war_id: war_id.to_owned(),
            name: name.to_owned(),
            colour: colour.to_owned(),
            sign,
            icon: None,
        })
    });
    factions.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(name: &str, colour: &str) -> Result<FactionEdit, &'static str> {
        FactionEdit {
            name: name.into(),
            colour: colour.into(),
            sign: Sign::Moon,
            icon: None,
        }
        .checked()
    }

    #[test]
    fn a_faction_needs_a_name_and_a_colour_that_can_be_seen() {
        let checked = edit(" Pale Choir ", "#C9A0FF").unwrap();
        assert_eq!(checked.name, "Pale Choir");
        assert_eq!(checked.colour, "#c9a0ff");
        assert!(edit(" ", "#c9a0ff").is_err());
        for wrong in ["", "#fff", "c9a0ff", "#c9a0fg", "#c9a0ff;", "red", "#ééé"] {
            assert!(edit("Pale Choir", wrong).is_err(), "{wrong}");
        }
        for dark in ["#000000", "#0b0a0a", "#301010", "#000080"] {
            assert!(edit("Pale Choir", dark).is_err(), "{dark}");
        }
    }

    #[test]
    fn players_could_have_made_the_ready_made_factions() {
        for faction in starter_factions("war", || Ok::<_, ()>(String::new())).unwrap() {
            assert!(edit(&faction.name, &faction.colour).is_ok(), "{faction:?}");
        }
    }
}

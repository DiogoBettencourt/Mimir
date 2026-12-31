use serde::{Deserialize, Serialize};

/// The kinds of ships that the map can draw. `map3d` has the same ones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ships {
    #[default]
    Cathedral,
    Renegade,
    Scrap,
    Living,
    Sail,
    Tomb,
    Pods,
}

impl Ships {
    pub const ALL: [Self; 7] = [
        Self::Cathedral,
        Self::Renegade,
        Self::Scrap,
        Self::Living,
        Self::Sail,
        Self::Tomb,
        Self::Pods,
    ];

    /// The same as in JSON and in the database.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cathedral => "cathedral",
            Self::Renegade => "renegade",
            Self::Scrap => "scrap",
            Self::Living => "living",
            Self::Sail => "sail",
            Self::Tomb => "tomb",
            Self::Pods => "pods",
        }
    }

    /// For players to read.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cathedral => "Cathedrals with guns and spires",
            Self::Renegade => "Renegades with horns and blades",
            Self::Scrap => "Scrap with a jaw full of teeth",
            Self::Living => "Living beasts with shells and thorns",
            Self::Sail => "Slender hulls under tall sails",
            Self::Tomb => "Black tombs with a cold light",
            Self::Pods => "Clean plates and round pods",
        }
    }
}

/// A kill team that a player leads in all campaigns of a War. Its rules and game values stay
/// in KTDash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub war_id: String,
    /// The faction that it fights for.
    pub faction_id: String,
    /// The player who leads it.
    pub owner_id: String,
    pub name: String,
    /// What it is on the tabletop, in the words of the player. Can be empty.
    pub kind: String,
    /// The address of its roster in KTDash, if it has one.
    pub ktdash: Option<String>,
    pub story: String,
    pub created_at: i64,
    /// The sheet with its stats and rules, if it has one.
    pub sheet_id: Option<String>,
    /// What flies over the planet of its game.
    #[serde(default)]
    pub ships: Ships,
}

/// What players decide about a kill team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamEdit {
    pub name: String,
    pub faction_id: String,
    pub owner_id: String,
    #[serde(default)]
    pub kind: String,
    /// Empty if it has no roster in KTDash.
    #[serde(default)]
    pub ktdash: String,
    #[serde(default)]
    pub story: String,
    #[serde(default)]
    pub ships: Ships,
}

impl TeamEdit {
    /// The edit without spaces around its texts, or what is wrong with it, for the player to read.
    /// Whether the faction and the owner exist is for the server to find out.
    pub fn checked(self) -> Result<Self, &'static str> {
        let edit = Self {
            name: checked_name(&self.name)?,
            kind: checked_line(&self.kind)?,
            story: checked_story(&self.story)?,
            ktdash: match self.ktdash.trim() {
                "" => String::new(),
                address => ktdash_address(address)
                    .ok_or("Use the address of a roster in KTDash, such as https://ktdash.app/rosters/abc, or leave it empty.")?,
            },
            ..self
        };
        Ok(edit)
    }
}

/// A member of a kill team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operative {
    pub id: String,
    pub war_id: String,
    pub team_id: String,
    pub name: String,
    /// What the others call them. Can be empty.
    pub nickname: String,
    /// What they do in the team, in the words of the player. Can be empty.
    pub role: String,
    pub story: String,
    pub created_at: i64,
    /// The entry with its stats in the sheet of its team, if a player chose one.
    pub profile_id: Option<String>,
}

/// What players decide about an operative.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperativeEdit {
    pub name: String,
    #[serde(default)]
    pub nickname: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub story: String,
    #[serde(default)]
    pub profile_id: Option<String>,
}

impl OperativeEdit {
    /// The edit without spaces around its texts, or what is wrong with it, for the player to read.
    /// Whether the sheet of the team has the entry is for the server to find out.
    pub fn checked(self) -> Result<Self, &'static str> {
        Ok(Self {
            name: checked_name(&self.name)?,
            nickname: checked_line(&self.nickname)?,
            role: checked_line(&self.role)?,
            story: checked_story(&self.story)?,
            profile_id: self.profile_id.filter(|id| !id.is_empty()),
        })
    }
}

/// How many letters a name or another short text of a team or an operative can have.
pub const LONGEST_LINE: usize = 60;
/// How many letters the story of a team or an operative can have.
pub const LONGEST_STORY: usize = 5000;

pub(crate) fn checked_line(text: &str) -> Result<String, &'static str> {
    let text = text.trim();
    match text.chars().count() > LONGEST_LINE {
        true => Err("Names and other short texts can have at most 60 letters."),
        false => Ok(text.to_owned()),
    }
}

pub(crate) fn checked_name(name: &str) -> Result<String, &'static str> {
    match checked_line(name)? {
        name if name.is_empty() => Err("The name is missing."),
        name => Ok(name),
    }
}

fn checked_story(story: &str) -> Result<String, &'static str> {
    let story = story.trim();
    match story.chars().count() > LONGEST_STORY {
        true => Err("The story can have at most 5000 letters."),
        false => Ok(story.to_owned()),
    }
}

/// The address of a page in KTDash, if it is one. Players press it, so nothing else gets through.
fn ktdash_address(text: &str) -> Option<String> {
    let rest = text.strip_prefix("https://").unwrap_or(text);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let page = rest.strip_prefix("ktdash.app/")?;
    let usual = |letter: char| letter.is_ascii_alphanumeric() || "/-_.?=&%#".contains(letter);
    let fits = !page.is_empty() && page.len() <= 200 && page.chars().all(usual);
    fits.then(|| format!("https://ktdash.app/{page}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team() -> TeamEdit {
        TeamEdit {
            name: " The Lamplighters ".into(),
            faction_id: "faction".into(),
            owner_id: "ansel".into(),
            kind: String::new(),
            ktdash: String::new(),
            story: "\nThey keep\nthe lamps. ".into(),
            ships: Ships::default(),
        }
    }

    #[test]
    fn ships_have_the_same_name_everywhere() {
        for ships in Ships::ALL {
            let json = serde_json::to_string(&ships).unwrap();
            assert_eq!(json, format!("\"{}\"", ships.name()));
        }
    }

    #[test]
    fn a_team_needs_a_name_of_a_sensible_length() {
        let checked = team().checked().unwrap();
        assert_eq!(checked.name, "The Lamplighters");
        assert_eq!(checked.story, "They keep\nthe lamps.");
        let named = |name: String| TeamEdit { name, ..team() }.checked();
        assert!(named("é".repeat(LONGEST_LINE)).is_ok());
        assert!(named("é".repeat(LONGEST_LINE + 1)).is_err());
        assert!(named("  ".into()).is_err());
        let story = "x".repeat(LONGEST_STORY + 1);
        assert!(TeamEdit { story, ..team() }.checked().is_err());
    }

    #[test]
    fn an_operative_needs_only_a_name() {
        let named = |name: &str| OperativeEdit {
            name: name.into(),
            ..OperativeEdit::default()
        };
        assert_eq!(named(" Vesna ").checked(), Ok(named("Vesna")));
        assert!(named("").checked().is_err());
        let role = "x".repeat(LONGEST_LINE + 1);
        assert!(
            OperativeEdit {
                role,
                ..named("Vesna")
            }
            .checked()
            .is_err()
        );
    }

    #[test]
    fn only_addresses_in_ktdash_are_accepted() {
        let address = |ktdash: &str| {
            let ktdash = ktdash.to_owned();
            TeamEdit { ktdash, ..team() }
                .checked()
                .ok()
                .map(|edit| edit.ktdash)
        };
        let roster = "https://ktdash.app/rosters/ZXFYrQBQta".to_owned();
        for same in [
            " https://ktdash.app/rosters/ZXFYrQBQta ",
            "https://www.ktdash.app/rosters/ZXFYrQBQta",
            "ktdash.app/rosters/ZXFYrQBQta",
        ] {
            assert_eq!(address(same).as_ref(), Some(&roster), "{same}");
        }
        assert_eq!(address(" "), Some(String::new()));
        for wrong in [
            "https://ktdash.app",
            "https://ktdash.app/",
            "http://ktdash.app/rosters/a",
            "javascript:alert(1)",
            "https://ktdash.app.example.org/rosters/a",
            "https://ktdash.app@example.org/rosters/a",
            "https://example.org/ktdash.app/rosters/a",
            "https://ktdash.app/rosters/a b",
            "https://ktdash.app/rosters/\"onclick",
        ] {
            assert_eq!(address(wrong), None, "{wrong}");
        }
    }
}

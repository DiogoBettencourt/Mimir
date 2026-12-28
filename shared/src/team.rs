use serde::{Deserialize, Serialize};

/// A kill team that a player leads in a campaign. Its stats and rules are in a sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub campaign_id: String,
    /// The faction that it fights for.
    pub faction_id: String,
    /// The player who leads it.
    pub owner_id: String,
    pub name: String,
    /// What it is on the tabletop, in the words of the player. Can be empty.
    pub kind: String,
    pub story: String,
    pub created_at: i64,
    /// The sheet with its stats and rules, if it has one.
    pub sheet_id: Option<String>,
}

/// What players decide about a kill team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamEdit {
    pub name: String,
    pub faction_id: String,
    pub owner_id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub story: String,
}

impl TeamEdit {
    /// The edit without spaces around its texts, or what is wrong with it, for the player to read.
    /// Whether the faction and the owner exist is for the server to find out.
    pub fn checked(self) -> Result<Self, &'static str> {
        let edit = Self {
            name: checked_name(&self.name)?,
            kind: checked_line(&self.kind)?,
            story: checked_story(&self.story)?,
            ..self
        };
        Ok(edit)
    }
}

/// A member of a kill team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operative {
    pub id: String,
    pub campaign_id: String,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn team() -> TeamEdit {
        TeamEdit {
            name: " The Lamplighters ".into(),
            faction_id: "faction".into(),
            owner_id: "ansel".into(),
            kind: String::new(),
            story: "\nThey keep\nthe lamps. ".into(),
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
}

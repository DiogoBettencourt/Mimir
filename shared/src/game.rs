use crate::deeds::{self, Fighter};
use serde::{Deserialize, Serialize};

/// A Kill Team game that two players play next on the tabletop. Each two have at most one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextGame {
    pub id: String,
    /// The War of the campaign, whose kill teams fight.
    pub war_id: String,
    pub campaign_id: String,
    /// The planet, by its address in the galaxy.
    pub place: String,
    /// The players with their kill teams. Their order means nothing, so the smaller ID of a player
    /// always comes first.
    pub player_a_id: String,
    pub team_a_id: String,
    pub player_b_id: String,
    pub team_b_id: String,
    /// The mission that it is played with, if the players chose one.
    #[serde(default)]
    pub mission_id: Option<String>,
}

impl NextGame {
    pub fn has_team(&self, id: &str) -> bool {
        self.team_a_id == id || self.team_b_id == id
    }

    pub fn has_player(&self, id: &str) -> bool {
        self.player_a_id == id || self.player_b_id == id
    }
}

/// What players decide about a next game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamePlan {
    pub place: String,
    /// The two kill teams that fight.
    pub team_a_id: String,
    pub team_b_id: String,
}

/// How a game ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    SideA,
    SideB,
    Draw,
}

/// A Kill Team game that was played, as a player reported it. It counts once another player has
/// confirmed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battle {
    pub id: String,
    /// The War of the campaign, whose kill teams fight.
    pub war_id: String,
    pub campaign_id: String,
    /// The planet, by its address in the galaxy.
    pub place: String,
    /// The players who led the two kill teams then. The order of the sides only matters for the
    /// outcome.
    pub player_a_id: String,
    pub team_a_id: String,
    pub player_b_id: String,
    pub team_b_id: String,
    pub outcome: Outcome,
    pub story: String,
    /// The operatives who fought. Empty if nobody wrote it down.
    #[serde(default, with = "crate::as_text")]
    pub fighters: Vec<Fighter>,
    /// Who reported it, or corrected the report last.
    pub reported_by_id: String,
    pub reported_at: i64,
    pub confirmed_by_id: Option<String>,
    pub confirmed_at: Option<i64>,
    /// The name of the mission that it was played with, if any. The rest of it is a
    /// [`PlayedMission`](crate::PlayedMission) in the same row, which comes on its own.
    #[serde(default)]
    pub mission_name: Option<String>,
}

impl Battle {
    pub fn is_confirmed(&self) -> bool {
        self.confirmed_by_id.is_some()
    }

    /// Any player can confirm a report, except the one whose word it is.
    pub fn can_be_confirmed_by(&self, user_id: &str) -> bool {
        !self.is_confirmed() && self.reported_by_id != user_id
    }

    pub fn has_team(&self, id: &str) -> bool {
        self.team_a_id == id || self.team_b_id == id
    }

    /// The kill team that won, if one did.
    pub fn winning_team(&self) -> Option<&str> {
        match self.outcome {
            Outcome::SideA => Some(&self.team_a_id),
            Outcome::SideB => Some(&self.team_b_id),
            Outcome::Draw => None,
        }
    }

    /// The player who won, if one did.
    pub fn winner(&self) -> Option<&str> {
        match self.outcome {
            Outcome::SideA => Some(&self.player_a_id),
            Outcome::SideB => Some(&self.player_b_id),
            Outcome::Draw => None,
        }
    }
}

/// What a player says about a game that was played. Whether the winner takes the planet follows from
/// the rules of the galaxy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleReport {
    pub place: String,
    /// The two kill teams that fought.
    pub team_a_id: String,
    pub team_b_id: String,
    pub outcome: Outcome,
    #[serde(default)]
    pub story: String,
    /// The operatives who fought, as far as the player says.
    #[serde(default)]
    pub fighters: Vec<Fighter>,
    /// Whether the mission stays with the game: that of the plan for a new report, or the one that
    /// the report has already.
    #[serde(default = "yes")]
    pub has_mission: bool,
}

fn yes() -> bool {
    true
}

impl BattleReport {
    /// How many letters the story can have.
    pub const LONGEST_STORY: usize = 5000;

    /// What is wrong with the report, for the player to read. Whether the planet and the teams
    /// exist, and whether they may fight there, is for the server to find out.
    pub fn problem(&self) -> Option<&'static str> {
        if self.team_a_id == self.team_b_id {
            return Some("Choose two different kill teams.");
        }
        if self.story.trim().chars().count() > Self::LONGEST_STORY {
            return Some("The story can have at most 5000 letters.");
        }
        deeds::problem(&self.fighters)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(outcome: Outcome) -> BattleReport {
        BattleReport {
            place: "place".into(),
            team_a_id: "one".into(),
            team_b_id: "other".into(),
            outcome,
            story: String::new(),
            fighters: Vec::new(),
            has_mission: true,
        }
    }

    fn battle(outcome: Outcome) -> Battle {
        Battle {
            id: "battle".into(),
            war_id: "war".into(),
            campaign_id: "campaign".into(),
            place: "place".into(),
            player_a_id: "ansel".into(),
            team_a_id: "one".into(),
            player_b_id: "bram".into(),
            team_b_id: "other".into(),
            outcome,
            story: String::new(),
            fighters: Vec::new(),
            reported_by_id: "ansel".into(),
            reported_at: 1,
            confirmed_by_id: None,
            confirmed_at: None,
            mission_name: None,
        }
    }

    #[test]
    fn only_another_player_confirms_a_report_and_only_once() {
        let open = battle(Outcome::Draw);
        assert!(!open.can_be_confirmed_by("ansel"));
        assert!(open.can_be_confirmed_by("bram"));
        let confirmed = Battle {
            confirmed_by_id: Some("bram".into()),
            confirmed_at: Some(2),
            ..open
        };
        assert!(!confirmed.can_be_confirmed_by("cato"));
    }

    #[test]
    fn the_outcome_says_who_won() {
        let won = |outcome| {
            let battle = battle(outcome);
            let (player, team) = (battle.winner(), battle.winning_team());
            Some((player?.to_owned(), team?.to_owned()))
        };
        assert_eq!(won(Outcome::SideA), Some(("ansel".into(), "one".into())));
        assert_eq!(won(Outcome::SideB), Some(("bram".into(), "other".into())));
        assert_eq!(won(Outcome::Draw), None);
    }

    #[test]
    fn a_report_has_to_make_sense() {
        assert_eq!(report(Outcome::SideA).problem(), None);
        assert_eq!(report(Outcome::Draw).problem(), None);
        let wrong = [
            BattleReport {
                team_b_id: "one".into(),
                ..report(Outcome::SideA)
            },
            BattleReport {
                story: "x".repeat(BattleReport::LONGEST_STORY + 1),
                ..report(Outcome::SideA)
            },
        ];
        for report in wrong {
            assert!(report.problem().is_some(), "{report:?}");
        }
    }
}

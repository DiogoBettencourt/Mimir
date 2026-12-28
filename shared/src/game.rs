use serde::{Deserialize, Serialize};

/// The Kill Team game that a campaign plays next on the tabletop. A campaign has at most one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextGame {
    pub id: String,
    pub campaign_id: String,
    pub planet_id: String,
    /// The two factions that fight. They are never the same, and their order means nothing.
    pub side_a_id: String,
    pub side_b_id: String,
}

/// What players decide about the next game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamePlan {
    pub planet_id: String,
    pub side_a_id: String,
    pub side_b_id: String,
}

/// How a game ended. It names a side and not who that was, so that it also fits kill teams.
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
    pub campaign_id: String,
    pub planet_id: String,
    /// The two factions that fought. Their order only matters for the outcome.
    pub side_a_id: String,
    pub side_b_id: String,
    pub outcome: Outcome,
    /// The faction that took the planet with this game, if one did.
    pub new_holder_id: Option<String>,
    pub story: String,
    /// Who reported it, or corrected the report last.
    pub reported_by_id: String,
    pub reported_at: i64,
    pub confirmed_by_id: Option<String>,
    pub confirmed_at: Option<i64>,
}

impl Battle {
    pub fn is_confirmed(&self) -> bool {
        self.confirmed_by_id.is_some()
    }

    /// Any player can confirm a report, except the one whose word it is.
    pub fn can_be_confirmed_by(&self, user_id: &str) -> bool {
        !self.is_confirmed() && self.reported_by_id != user_id
    }

    /// The winner and the loser, unless it was a draw.
    pub fn winner_and_loser(&self) -> Option<(&str, &str)> {
        match self.outcome {
            Outcome::SideA => Some((&self.side_a_id, &self.side_b_id)),
            Outcome::SideB => Some((&self.side_b_id, &self.side_a_id)),
            Outcome::Draw => None,
        }
    }
}

/// What a player says about a game that was played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleReport {
    pub planet_id: String,
    pub side_a_id: String,
    pub side_b_id: String,
    pub outcome: Outcome,
    /// Whether the winner holds the planet now.
    pub takes_planet: bool,
    #[serde(default)]
    pub story: String,
}

impl BattleReport {
    /// How many letters the story can have.
    pub const LONGEST_STORY: usize = 5000;

    /// What is wrong with the report, for the player to read. Whether the planet and the factions
    /// exist is for the server to find out.
    pub fn problem(&self) -> Option<&'static str> {
        if self.side_a_id == self.side_b_id {
            return Some("Choose two different factions.");
        }
        if self.takes_planet && self.outcome == Outcome::Draw {
            return Some("Nobody takes a planet with a draw.");
        }
        if self.story.trim().chars().count() > Self::LONGEST_STORY {
            return Some("The story can have at most 5000 letters.");
        }
        None
    }

    /// Who takes the planet, if it is not already theirs.
    pub fn new_holder(&self, holder: Option<&str>) -> Option<&str> {
        let winner = match self.outcome {
            Outcome::SideA => &self.side_a_id,
            Outcome::SideB => &self.side_b_id,
            Outcome::Draw => return None,
        };
        (self.takes_planet && holder != Some(winner)).then_some(winner)
    }

    /// Whether this is the game that was planned. The players may have changed sides at the table,
    /// so only the planet counts.
    pub fn ends(&self, plan: &NextGame) -> bool {
        self.planet_id == plan.planet_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(outcome: Outcome) -> BattleReport {
        BattleReport {
            planet_id: "planet".into(),
            side_a_id: "one".into(),
            side_b_id: "other".into(),
            outcome,
            takes_planet: outcome != Outcome::Draw,
            story: String::new(),
        }
    }

    fn battle(outcome: Outcome) -> Battle {
        Battle {
            id: "battle".into(),
            campaign_id: "campaign".into(),
            planet_id: "planet".into(),
            side_a_id: "one".into(),
            side_b_id: "other".into(),
            outcome,
            new_holder_id: None,
            story: String::new(),
            reported_by_id: "ansel".into(),
            reported_at: 1,
            confirmed_by_id: None,
            confirmed_at: None,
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
        let sides = |outcome| {
            let battle = battle(outcome);
            let sides = battle.winner_and_loser();
            sides.map(|(winner, loser)| (winner.to_owned(), loser.to_owned()))
        };
        let pair = |one: &str, other: &str| Some((one.to_owned(), other.to_owned()));
        assert_eq!(sides(Outcome::SideA), pair("one", "other"));
        assert_eq!(sides(Outcome::SideB), pair("other", "one"));
        assert_eq!(sides(Outcome::Draw), None);
    }

    #[test]
    fn only_a_winner_who_does_not_hold_the_planet_takes_it() {
        let won = report(Outcome::SideB);
        assert_eq!(won.new_holder(None), Some("other"));
        assert_eq!(won.new_holder(Some("one")), Some("other"));
        assert_eq!(won.new_holder(Some("other")), None);
        let left = BattleReport {
            takes_planet: false,
            ..won
        };
        assert_eq!(left.new_holder(Some("one")), None);
        assert_eq!(report(Outcome::Draw).new_holder(None), None);
    }

    #[test]
    fn a_report_has_to_make_sense() {
        assert_eq!(report(Outcome::SideA).problem(), None);
        assert_eq!(report(Outcome::Draw).problem(), None);
        let wrong = [
            BattleReport {
                side_b_id: "one".into(),
                ..report(Outcome::SideA)
            },
            BattleReport {
                takes_planet: true,
                ..report(Outcome::Draw)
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

    #[test]
    fn a_game_on_the_planned_planet_ends_the_plan() {
        let plan = NextGame {
            id: "plan".into(),
            campaign_id: "campaign".into(),
            planet_id: "planet".into(),
            side_a_id: "other".into(),
            side_b_id: "third".into(),
        };
        assert!(report(Outcome::Draw).ends(&plan));
        let elsewhere = NextGame {
            planet_id: "elsewhere".into(),
            ..plan
        };
        assert!(!report(Outcome::Draw).ends(&elsewhere));
    }
}

//! What operatives did in games.

use crate::Battle;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// What became of an operative in a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fate {
    /// Still stood at the end.
    Standing,
    /// Was taken out, but lives to fight another day.
    TakenOut,
    /// Died for good.
    Fallen,
}

/// An operative who fought in a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fighter {
    pub operative_id: String,
    pub kills: u32,
    pub fate: Fate,
    /// What the game left them with, or how they died, in the words of the player. Can be empty.
    pub scar: String,
}

impl Fighter {
    /// More than anyone has on a table.
    pub const MOST_KILLS: u32 = 99;
    /// How many letters a scar can have.
    pub const LONGEST_SCAR: usize = 200;
}

/// What is wrong with a list of fighters, for the player to read.
pub(crate) fn problem(fighters: &[Fighter]) -> Option<&'static str> {
    let mut seen = HashSet::new();
    if !fighters.iter().all(|one| seen.insert(&one.operative_id)) {
        return Some("An operative can only fight once in a game.");
    }
    if fighters.iter().any(|one| one.kills > Fighter::MOST_KILLS) {
        return Some("An operative can have at most 99 kills in a game.");
    }
    let scars = fighters.iter().map(|one| one.scar.trim().chars().count());
    if scars.max() > Some(Fighter::LONGEST_SCAR) {
        return Some("A scar can have at most 200 letters.");
    }
    None
}

/// What an operative did in all games that count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deeds<'a> {
    /// The games with what they did there, in the order of the list they come from.
    pub games: Vec<(&'a Battle, &'a Fighter)>,
    pub kills: u32,
    pub taken_out: usize,
    /// The game in which they died, if they did.
    pub fell: Option<&'a Battle>,
}

impl<'a> Deeds<'a> {
    pub fn of(operative_id: &str, battles: &'a [Battle]) -> Self {
        let mut deeds = Self::default();
        for battle in battles.iter().filter(|battle| battle.is_confirmed()) {
            let mut fighters = battle.fighters.iter();
            let Some(fighter) = fighters.find(|one| one.operative_id == operative_id) else {
                continue;
            };
            deeds.games.push((battle, fighter));
            deeds.kills += fighter.kills;
            match fighter.fate {
                Fate::Standing => {}
                Fate::TakenOut => deeds.taken_out += 1,
                Fate::Fallen => deeds.fell = Some(battle),
            }
        }
        deeds
    }
}

/// Keeps a list as text in one column, and an empty one as nothing.
pub(crate) mod as_text {
    use super::Fighter;
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};

    pub fn serialize<S: Serializer>(fighters: &[Fighter], to: S) -> Result<S::Ok, S::Error> {
        let text = match fighters.is_empty() {
            true => None,
            false => Some(serde_json::to_string(fighters).map_err(ser::Error::custom)?),
        };
        text.serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Fighter>, D::Error> {
        match Option::<String>::deserialize(from)? {
            None => Ok(Vec::new()),
            Some(text) => serde_json::from_str(&text).map_err(de::Error::custom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Outcome;

    fn fighter(operative_id: &str, kills: u32, fate: Fate) -> Fighter {
        Fighter {
            operative_id: operative_id.into(),
            kills,
            fate,
            scar: String::new(),
        }
    }

    fn battle(id: &str, confirmed: bool, fighters: Vec<Fighter>) -> Battle {
        Battle {
            id: id.into(),
            campaign_id: "campaign".into(),
            planet_id: "planet".into(),
            side_a_id: "one".into(),
            side_b_id: "other".into(),
            team_a_id: Some("one team".into()),
            team_b_id: Some("other team".into()),
            outcome: Outcome::Draw,
            new_holder_id: None,
            story: String::new(),
            fighters,
            reported_by_id: "ansel".into(),
            reported_at: 1,
            confirmed_by_id: confirmed.then(|| "bram".into()),
            confirmed_at: confirmed.then_some(2),
        }
    }

    #[test]
    fn only_confirmed_games_add_to_what_an_operative_did() {
        let vesna = |kills, fate| {
            vec![
                fighter("osk", 5, Fate::Fallen),
                fighter("vesna", kills, fate),
            ]
        };
        let battles = [
            battle("waiting", false, vesna(9, Fate::Fallen)),
            battle("second", true, vesna(2, Fate::TakenOut)),
            battle("without", true, vec![]),
            battle("first", true, vesna(1, Fate::Standing)),
        ];
        let deeds = Deeds::of("vesna", &battles);
        let games: Vec<_> = deeds.games.iter().map(|(battle, _)| &battle.id).collect();
        assert_eq!(games, ["second", "first"]);
        assert_eq!((deeds.kills, deeds.taken_out, deeds.fell), (3, 1, None));
        assert_eq!(Deeds::of("osk", &battles).fell, Some(&battles[3]));
        assert_eq!(Deeds::of("nobody", &battles), Deeds::default());
    }

    #[test]
    fn a_battle_keeps_its_fighters_as_text() {
        let one = battle("one", true, vec![fighter("vesna", 2, Fate::TakenOut)]);
        let value = serde_json::to_value(&one).unwrap();
        let text = r#"[{"operative_id":"vesna","kills":2,"fate":"taken_out","scar":""}]"#;
        assert_eq!(value["fighters"], text);
        assert_eq!(serde_json::from_value::<Battle>(value).unwrap(), one);
        let nobody = battle("nobody", true, vec![]);
        let mut value = serde_json::to_value(&nobody).unwrap();
        assert!(value["fighters"].is_null());
        // As in the log from before there was such a list.
        value.as_object_mut().unwrap().remove("fighters");
        assert_eq!(serde_json::from_value::<Battle>(value).unwrap(), nobody);
    }

    #[test]
    fn fighters_have_to_make_sense() {
        let vesna = fighter("vesna", 99, Fate::Standing);
        assert_eq!(problem(&[]), None);
        assert_eq!(
            problem(&[vesna.clone(), fighter("osk", 0, Fate::Fallen)]),
            None
        );
        assert!(problem(&[vesna.clone(), vesna.clone()]).is_some());
        assert!(problem(&[fighter("vesna", 100, Fate::Standing)]).is_some());
        let scar = "x".repeat(Fighter::LONGEST_SCAR + 1);
        assert!(problem(&[Fighter { scar, ..vesna }]).is_some());
    }
}

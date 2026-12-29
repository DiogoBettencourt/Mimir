//! What players keep track of during a game, on several phones at once.
//!
//! Nothing here applies a rule of the game. It only keeps what the players say.

use crate::{Fate, Fighter};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What players keep track of in the next game, as the database has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveGame {
    pub game_id: String,
    #[serde(with = "as_text")]
    pub state: Live,
}

/// How a game stands, or a change to that, which has only what changed.
///
/// A change says how something is now, such as 5 damage taken, and not what was added. So it does
/// no harm if it arrives twice, and of two changes to the same thing the last one counts. The
/// server merges it with SQLite's `json_patch`, which does the same as [`Live::merge`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Live {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mission: Option<Mission>,
    /// The points of each kill team.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub scores: BTreeMap<String, u8>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub operatives: BTreeMap<String, Condition>,
}

/// The mission, in the words of the players.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mission {
    pub name: String,
    pub text: String,
    /// Where to read more: a page in a book, or a link.
    pub source: String,
}

/// How an operative is doing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Condition {
    /// How much damage it has taken.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage: Option<u8>,
    /// The turn in which it was activated last, or 0. A new turn then begins with nobody activated,
    /// also if a phone without a connection sends an activation of the turn before later on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activated: Option<u8>,
    /// Whether it is out of this game. Only a report can say that it fell for good.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out: Option<bool>,
    /// Whether it did not come to this game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub away: Option<bool>,
}

impl Mission {
    pub const LONGEST_NAME: usize = 100;
    pub const LONGEST_TEXT: usize = 2000;
    pub const LONGEST_SOURCE: usize = 300;
}

impl Live {
    /// The highest number that anything here can have.
    pub const HIGHEST: u8 = 99;
    const MOST_ENTRIES: usize = 200;
    const LONGEST_ID: usize = 43;

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn turn(&self) -> u8 {
        self.turn.unwrap_or(1)
    }

    pub fn score(&self, team_id: &str) -> u8 {
        self.scores.get(team_id).copied().unwrap_or_default()
    }

    pub fn damage(&self, operative_id: &str) -> u8 {
        self.of(operative_id, |one| one.damage).unwrap_or_default()
    }

    pub fn is_activated(&self, operative_id: &str) -> bool {
        self.of(operative_id, |one| one.activated) == Some(self.turn())
    }

    pub fn is_out(&self, operative_id: &str) -> bool {
        self.of(operative_id, |one| one.out) == Some(true)
    }

    pub fn is_away(&self, operative_id: &str) -> bool {
        self.of(operative_id, |one| one.away) == Some(true)
    }

    fn of<T>(&self, operative_id: &str, what: impl Fn(&Condition) -> Option<T>) -> Option<T> {
        what(self.operatives.get(operative_id)?)
    }

    /// What a report says about these operatives, for the players to go on from. It never says that
    /// one fell for good, because only players decide that.
    pub fn fighters<'a>(&self, operatives: impl Iterator<Item = &'a str>) -> Vec<Fighter> {
        let here = operatives.filter(|id| !self.is_away(id));
        here.map(|id| Fighter {
            operative_id: id.to_owned(),
            kills: 0,
            fate: if self.is_out(id) {
                Fate::TakenOut
            } else {
                Fate::Standing
            },
            scar: String::new(),
        })
        .collect()
    }

    /// A change that concerns only one operative.
    pub fn about(operative_id: &str, condition: Condition) -> Self {
        Self {
            operatives: BTreeMap::from([(operative_id.to_owned(), condition)]),
            ..Self::default()
        }
    }

    /// Adds a later change.
    pub fn merge(&mut self, later: &Self) {
        fn take<T: Clone>(old: &mut Option<T>, new: &Option<T>) {
            if new.is_some() {
                old.clone_from(new);
            }
        }
        take(&mut self.turn, &later.turn);
        take(&mut self.mission, &later.mission);
        self.scores.extend(later.scores.clone());
        for (id, new) in &later.operatives {
            let old = self.operatives.entry(id.clone()).or_default();
            take(&mut old.damage, &new.damage);
            take(&mut old.activated, &new.activated);
            take(&mut old.out, &new.out);
            take(&mut old.away, &new.away);
        }
    }

    /// What is wrong with a change, for the player to read.
    pub fn problem(&self) -> Option<&'static str> {
        let conditions = self.operatives.values();
        let numbers = conditions.flat_map(|one| [one.damage, one.activated]);
        let mut numbers = numbers
            .flatten()
            .chain(self.turn)
            .chain(self.scores.values().copied());
        if numbers.any(|number| number > Self::HIGHEST) {
            return Some("The numbers can be at most 99.");
        }
        if self.turn == Some(0) {
            return Some("The first turn is 1.");
        }
        let ids = || self.operatives.keys().chain(self.scores.keys());
        if ids().count() > Self::MOST_ENTRIES || ids().any(|id| id.len() > Self::LONGEST_ID) {
            return Some("This is too much for one game.");
        }
        let mission = self.mission.as_ref()?;
        let is_long = |text: &str, longest| text.chars().count() > longest;
        if is_long(&mission.name, Mission::LONGEST_NAME)
            || is_long(&mission.text, Mission::LONGEST_TEXT)
            || is_long(&mission.source, Mission::LONGEST_SOURCE)
        {
            return Some("The mission is too long. Shorten it to what you need at the table.");
        }
        None
    }
}

/// One phone's side of a game: what the server said last, and the changes it does not have yet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sync {
    arrived: Live,
    /// On its way to the server. Nobody knows whether it got there until an answer comes.
    sending: Live,
    /// Made since.
    waiting: Live,
}

impl Sync {
    /// Starts with changes that an earlier visit could not send.
    pub fn new(arrived: Live, unsent: Live) -> Self {
        Self {
            arrived,
            waiting: unsent,
            sending: Live::default(),
        }
    }

    /// How the game stands for this phone, with its own changes.
    pub fn shown(&self) -> Live {
        let mut shown = self.arrived.clone();
        shown.merge(&self.unsent());
        shown
    }

    /// What the server may not have yet.
    pub fn unsent(&self) -> Live {
        let mut unsent = self.sending.clone();
        unsent.merge(&self.waiting);
        unsent
    }

    pub fn change(&mut self, change: &Live) {
        self.waiting.merge(change);
    }

    /// Takes everything that should be sent now, which can be empty.
    pub fn send(&mut self) -> Live {
        self.sending = self.unsent();
        self.waiting = Live::default();
        self.sending.clone()
    }

    /// The server answered with how the game stands, what was sent included.
    pub fn arrived(&mut self, state: Live) {
        self.arrived = state;
        self.sending = Live::default();
    }

    /// There was no answer, so what was sent has to be sent again.
    pub fn failed(&mut self) {
        self.waiting = self.unsent();
        self.sending = Live::default();
    }

    /// The server will never take what was sent.
    pub fn refused(&mut self) {
        self.sending = Live::default();
    }
}

/// Keeps the state as text in one column.
mod as_text {
    use super::Live;
    use serde::{Deserialize, Deserializer, Serializer, de, ser};

    pub fn serialize<S: Serializer>(state: &Live, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&serde_json::to_string(state).map_err(ser::Error::custom)?)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Live, D::Error> {
        serde_json::from_str(&String::deserialize(from)?).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hurt(id: &str, damage: u8) -> Live {
        let damage = Some(damage);
        Live::about(
            id,
            Condition {
                damage,
                ..Condition::default()
            },
        )
    }

    #[test]
    fn a_change_leaves_everything_else_as_it_was() {
        let mut state = hurt("vesna", 3);
        state.merge(&Live::about(
            "vesna",
            Condition {
                out: Some(true),
                ..Condition::default()
            },
        ));
        state.merge(&Live {
            turn: Some(2),
            scores: BTreeMap::from([("lamps".into(), 4)]),
            ..Live::default()
        });
        assert_eq!((state.damage("vesna"), state.turn()), (3, 2));
        assert!(state.is_out("vesna") && !state.is_out("osk"));
        assert_eq!((state.score("lamps"), state.score("cogs")), (4, 0));
    }

    #[test]
    fn a_new_turn_begins_with_nobody_activated() {
        let activated = |turn| {
            Live::about(
                "vesna",
                Condition {
                    activated: Some(turn),
                    ..Condition::default()
                },
            )
        };
        let mut state = activated(1);
        assert!(state.is_activated("vesna"));
        state.merge(&Live {
            turn: Some(2),
            ..Live::default()
        });
        assert!(!state.is_activated("vesna"));
        // From a phone that did not know about the new turn.
        state.merge(&activated(1));
        assert!(!state.is_activated("vesna"));
        state.merge(&activated(2));
        assert!(state.is_activated("vesna"));
    }

    #[test]
    fn a_report_starts_with_who_came_and_who_was_taken_out() {
        let mut state = hurt("vesna", 3);
        for (id, out, away) in [("osk", true, false), ("pell", false, true)] {
            let (out, away) = (Some(out), Some(away));
            state.merge(&Live::about(
                id,
                Condition {
                    out,
                    away,
                    ..Condition::default()
                },
            ));
        }
        let fighters = state.fighters(["vesna", "osk", "pell", "tam"].into_iter());
        let found: Vec<_> = fighters
            .iter()
            .map(|one| (one.operative_id.as_str(), one.fate))
            .collect();
        let expected = [
            ("vesna", Fate::Standing),
            ("osk", Fate::TakenOut),
            ("tam", Fate::Standing),
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn changes_wait_until_the_server_has_them() {
        let mut phone = Sync::default();
        phone.change(&hurt("vesna", 2));
        assert_eq!(phone.send(), hurt("vesna", 2));
        // Made while the first one is on its way.
        phone.change(&hurt("vesna", 5));
        phone.failed();
        assert_eq!(phone.shown().damage("vesna"), 5);
        assert_eq!(phone.unsent(), hurt("vesna", 5));
        assert_eq!(phone.send(), hurt("vesna", 5));
        phone.change(&hurt("osk", 1));
        phone.arrived(hurt("vesna", 5));
        assert_eq!(phone.unsent(), hurt("osk", 1));
        assert_eq!(phone.shown().damage("vesna"), 5);
    }

    #[test]
    fn an_answer_does_not_take_back_a_newer_tap() {
        let mut phone = Sync::default();
        phone.change(&hurt("vesna", 2));
        phone.send();
        phone.change(&hurt("vesna", 3));
        phone.arrived(hurt("vesna", 2));
        assert_eq!(phone.shown().damage("vesna"), 3);
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        assert_eq!(hurt("vesna", 99).problem(), None);
        assert!(hurt("vesna", 100).problem().is_some());
        assert!(hurt(&"x".repeat(44), 1).problem().is_some());
        let turn = Live {
            turn: Some(0),
            ..Live::default()
        };
        assert!(turn.problem().is_some());
        let mission = |text: String| Live {
            mission: Some(Mission {
                text,
                ..Mission::default()
            }),
            ..Live::default()
        };
        assert_eq!(mission("é".repeat(2000)).problem(), None);
        assert!(mission("x".repeat(2001)).problem().is_some());
    }

    #[test]
    fn a_change_says_only_what_changed() {
        let text = serde_json::to_string(&hurt("vesna", 0)).unwrap();
        assert_eq!(text, r#"{"operatives":{"vesna":{"damage":0}}}"#);
    }
}

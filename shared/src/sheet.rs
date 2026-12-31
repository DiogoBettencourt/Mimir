//! The stats and rules of a kind of kill team, as players fill them in, in their own words.
//!
//! A sheet belongs to a player and not to a campaign, so that it is filled in once and used by
//! teams in every campaign.

use crate::team::{checked_line, checked_name};
use crate::{Operative, Player};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// What a player filled in about a kind of kill team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    pub id: String,
    /// The player who filled it in.
    pub owner_id: String,
    pub name: String,
    #[serde(with = "as_text")]
    pub content: SheetContent,
    /// Counts the changes, so that nobody saves over a change that they have not seen.
    pub revision: u32,
    pub created_at: i64,
    pub updated_at: i64,
    /// When its owner removed it. They can bring it back.
    pub removed_at: Option<i64>,
}

impl Sheet {
    /// Everyone who may see a sheet can use and copy it, but only its owner changes it: it can be
    /// in use in campaigns that the others do not know about.
    pub fn can_be_changed_by(&self, user_id: &str) -> bool {
        self.owner_id == user_id
    }
}

/// A sheet as it was before a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetVersion {
    pub sheet_id: String,
    pub revision: u32,
    pub name: String,
    #[serde(with = "as_text")]
    pub content: SheetContent,
    /// When it was saved like this.
    pub updated_at: i64,
}

impl SheetVersion {
    /// How many of them each sheet keeps.
    pub const KEPT: u32 = 30;
}

/// A version in the list of earlier ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionSummary {
    pub revision: u32,
    pub name: String,
    pub updated_at: i64,
    pub operatives: u32,
    pub rules: u32,
}

/// A sheet in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetSummary {
    pub id: String,
    pub name: String,
    pub owner_id: String,
    pub owner_name: String,
    pub operatives: u32,
    pub rules: u32,
    pub removed_at: Option<i64>,
}

/// A sheet with who filled it in, and the kill teams that use it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetDetails {
    pub sheet: Sheet,
    pub owner: Player,
    /// Only those in Wars of the player who asks.
    pub teams: Vec<SheetUse>,
}

/// A kill team that uses a sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetUse {
    /// The latest campaign in the War of the team that the player who asks is in.
    pub campaign_id: String,
    pub campaign_name: String,
    pub team_id: String,
    pub team_name: String,
}

/// What a new sheet starts with.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewSheet {
    pub name: String,
    /// The sheet to copy, or nothing for an empty one.
    #[serde(default)]
    pub copy_of: Option<String>,
}

/// What a sheet should say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetEdit {
    pub name: String,
    pub content: SheetContent,
    /// The one that the player changed.
    pub revision: u32,
}

/// The sheet that a kill team should use, or nothing to start a new one from its operatives.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetChoice {
    #[serde(default)]
    pub sheet_id: Option<String>,
}

/// Everything that a sheet says. What is missing was not filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetContent {
    #[serde(default)]
    pub operatives: Vec<Profile>,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

/// A kind of operative.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Random text, which only this sheet and its copies use.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub wounds: Option<u8>,
    /// How many actions it can take, and how far it moves.
    #[serde(default)]
    pub actions: Option<u8>,
    #[serde(default)]
    pub movement: Option<u8>,
    /// The lowest roll that saves it.
    #[serde(default)]
    pub save: Option<u8>,
    #[serde(default)]
    pub weapons: Vec<Weapon>,
    /// The IDs of its abilities and unique actions.
    #[serde(default)]
    pub rules: Vec<String>,
    /// Where the player's book has it.
    #[serde(default)]
    pub page: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weapon {
    pub name: String,
    #[serde(default)]
    pub attacks: Option<u8>,
    /// The lowest roll that hits.
    #[serde(default)]
    pub hit: Option<u8>,
    #[serde(default)]
    pub damage: Option<u8>,
    #[serde(default)]
    pub critical: Option<u8>,
    /// What is special about it, in a few words.
    #[serde(default)]
    pub note: String,
    /// The IDs of the weapon rules that it shares with others.
    #[serde(default)]
    pub rules: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    Ability,
    /// An action that only some operatives have.
    Action,
    /// What several weapons have in common.
    Weapon,
    Ploy,
    Equipment,
}

impl RuleKind {
    pub const ALL: [Self; 5] = [
        Self::Ploy,
        Self::Equipment,
        Self::Ability,
        Self::Action,
        Self::Weapon,
    ];

    /// Whether the whole team has it, and not some of its operatives or weapons.
    pub fn is_of_team(self) -> bool {
        matches!(self, Self::Ploy | Self::Equipment)
    }

    /// Whether operatives have it.
    pub fn is_of_operative(self) -> bool {
        matches!(self, Self::Ability | Self::Action)
    }
}

/// A rule, written once for all operatives or weapons that have it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// Random text, which only this sheet and its copies use.
    pub id: String,
    pub kind: RuleKind,
    pub name: String,
    /// Such as `1 AP`. Can be empty.
    #[serde(default)]
    pub cost: String,
    /// What it does, in the words of the player.
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub page: String,
}

/// How many letters the text of a rule can have, and the short note of a weapon.
pub const LONGEST_RULE: usize = 1500;
pub const LONGEST_NOTE: usize = 200;
/// How many letters a cost or a page can have.
pub const LONGEST_COST: usize = 20;
/// The highest number that a stat can have.
pub const HIGHEST_STAT: u8 = 99;

const MOST_PROFILES: usize = 40;
const MOST_WEAPONS: usize = 15;
const MOST_RULES: usize = 200;
/// How many bytes a whole sheet can have. The server reads and writes it as one.
const LARGEST: usize = 200_000;
const LONGEST_ID: usize = 43;

impl SheetEdit {
    /// The edit without spaces around its texts, or what is wrong with it, for the player to read.
    pub fn checked(self) -> Result<Self, &'static str> {
        Ok(Self {
            name: checked_name(&self.name)?,
            content: self.content.checked()?,
            ..self
        })
    }
}

impl SheetContent {
    fn checked(mut self) -> Result<Self, &'static str> {
        if self.operatives.len() > MOST_PROFILES || self.rules.len() > MOST_RULES {
            return Err("A sheet can have at most 40 kinds of operatives and 200 rules.");
        }
        for profile in &mut self.operatives {
            profile.name = checked_name(&profile.name)?;
            profile.page = checked_short(&profile.page)?;
            let stats = [
                profile.wounds,
                profile.actions,
                profile.movement,
                profile.save,
            ];
            checked_stats(&stats)?;
            if profile.weapons.len() > MOST_WEAPONS {
                return Err("An operative can have at most 15 weapons.");
            }
            for weapon in &mut profile.weapons {
                weapon.name = checked_name(&weapon.name)?;
                weapon.note = checked_text(&weapon.note, LONGEST_NOTE)?;
                checked_stats(&[weapon.attacks, weapon.hit, weapon.damage, weapon.critical])?;
            }
        }
        for rule in &mut self.rules {
            rule.name = checked_name(&rule.name)?;
            rule.cost = checked_short(&rule.cost)?;
            rule.page = checked_short(&rule.page)?;
            rule.text = checked_text(&rule.text, LONGEST_RULE)?;
        }
        if !are_ids(self.operatives.iter().map(|one| &one.id))
            || !are_ids(self.rules.iter().map(|one| &one.id))
        {
            return Err("Two parts of the sheet have the same ID, or one has none.");
        }
        self.forget_missing_rules();
        match serde_json::to_string(&self) {
            Ok(text) if text.len() <= LARGEST => Ok(self),
            _ => Err("The sheet is too long. Shorten some of its rules."),
        }
    }

    /// Takes rules away from operatives and weapons if the sheet does not have them, or if they
    /// are of another kind now.
    fn forget_missing_rules(&mut self) {
        let of = |fits: fn(RuleKind) -> bool| -> HashSet<String> {
            let rules = self.rules.iter().filter(|rule| fits(rule.kind));
            rules.map(|rule| rule.id.clone()).collect()
        };
        let for_operatives = of(RuleKind::is_of_operative);
        let for_weapons = of(|kind| kind == RuleKind::Weapon);
        let keep = |rules: &mut Vec<String>, known: &HashSet<String>| {
            let mut seen = HashSet::new();
            rules.retain(|id| known.contains(id) && seen.insert(id.clone()));
        };
        for profile in &mut self.operatives {
            keep(&mut profile.rules, &for_operatives);
            for weapon in &mut profile.weapons {
                keep(&mut weapon.rules, &for_weapons);
            }
        }
    }

    /// A start for a sheet: one entry for each role that the operatives have, or for each name
    /// where they have none.
    pub fn of(operatives: &[Operative], mut new_id: impl FnMut() -> String) -> Self {
        let mut content = Self::default();
        for one in operatives {
            if content.profile_for(one).is_none() && content.operatives.len() < MOST_PROFILES {
                let name = if one.role.is_empty() {
                    &one.name
                } else {
                    &one.role
                };
                content.operatives.push(Profile {
                    id: new_id(),
                    name: name.clone(),
                    ..Profile::default()
                });
            }
        }
        content
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.operatives.iter().find(|one| one.id == id)
    }

    /// The entry that an operative is linked to, or else the one that is called like its role or
    /// its name.
    pub fn profile_for(&self, operative: &Operative) -> Option<&Profile> {
        let linked = operative
            .profile_id
            .as_ref()
            .and_then(|id| self.profile(id));
        linked.or_else(|| {
            [&operative.role, &operative.name]
                .into_iter()
                .filter(|name| !name.is_empty())
                .find_map(|name| {
                    let mut all = self.operatives.iter();
                    all.find(|one| one.name.to_lowercase() == name.to_lowercase())
                })
        })
    }

    pub fn rule(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|rule| rule.id == id)
    }

    pub fn rules_of(&self, kind: RuleKind) -> impl Iterator<Item = &Rule> {
        self.rules.iter().filter(move |rule| rule.kind == kind)
    }

    /// The names of the operatives that have a rule, themselves or on a weapon.
    pub fn who_has(&self, rule: &str) -> Vec<&str> {
        let has = |rules: &[String]| rules.iter().any(|id| id == rule);
        let operatives = self
            .operatives
            .iter()
            .filter(|one| has(&one.rules) || one.weapons.iter().any(|weapon| has(&weapon.rules)));
        operatives.map(|one| one.name.as_str()).collect()
    }
}

/// Whether these can tell the parts of a sheet apart.
fn are_ids<'a>(mut ids: impl Iterator<Item = &'a String>) -> bool {
    let mut seen = HashSet::new();
    ids.all(|id| !id.is_empty() && id.len() <= LONGEST_ID && seen.insert(id))
}

fn checked_short(text: &str) -> Result<String, &'static str> {
    let text = checked_line(text)?;
    match text.chars().count() > LONGEST_COST {
        true => Err("A cost or a page can have at most 20 letters."),
        false => Ok(text),
    }
}

fn checked_text(text: &str, longest: usize) -> Result<String, &'static str> {
    let text = text.trim();
    match text.chars().count() > longest {
        true => {
            Err("A rule can have at most 1500 letters, and the note of a weapon 200. Shorten it.")
        }
        false => Ok(text.to_owned()),
    }
}

fn checked_stats(stats: &[Option<u8>]) -> Result<(), &'static str> {
    match stats.iter().flatten().any(|stat| *stat > HIGHEST_STAT) {
        true => Err("The numbers can be at most 99."),
        false => Ok(()),
    }
}

/// Keeps the content as text in one column.
mod as_text {
    use super::SheetContent;
    use serde::{Deserialize, Deserializer, Serializer, de, ser};

    pub fn serialize<S: Serializer>(content: &SheetContent, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&serde_json::to_string(content).map_err(ser::Error::custom)?)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<SheetContent, D::Error> {
        serde_json::from_str(&String::deserialize(from)?).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: &str, kind: RuleKind) -> Rule {
        Rule {
            id: id.into(),
            kind,
            name: " Keeps the light ".into(),
            cost: "1 AP".into(),
            text: "Friends next to it\nsee in the dark. ".into(),
            page: String::new(),
        }
    }

    fn profile(id: &str, name: &str) -> Profile {
        Profile {
            id: id.into(),
            name: name.into(),
            ..Profile::default()
        }
    }

    fn edit(content: SheetContent) -> SheetEdit {
        SheetEdit {
            name: "Lamp keepers".into(),
            content,
            revision: 1,
        }
    }

    fn with(change: impl Fn(&mut Profile)) -> Result<SheetEdit, &'static str> {
        let mut one = profile("a", "Medic");
        change(&mut one);
        let operatives = vec![one];
        edit(SheetContent {
            operatives,
            rules: vec![],
        })
        .checked()
    }

    fn operative(name: &str, role: &str, profile_id: Option<&str>) -> Operative {
        Operative {
            id: name.into(),
            war_id: "war".into(),
            team_id: "team".into(),
            name: name.into(),
            nickname: String::new(),
            role: role.into(),
            story: String::new(),
            created_at: 0,
            profile_id: profile_id.map(Into::into),
        }
    }

    #[test]
    fn everything_but_the_names_can_stay_empty() {
        assert!(edit(SheetContent::default()).checked().is_ok());
        assert!(with(|_| ()).is_ok());
        assert!(with(|one| one.name = " ".into()).is_err());
        assert!(with(|one| one.weapons = vec![Weapon::default()]).is_err());
        let named = Weapon {
            name: " Long lamp ".into(),
            ..Weapon::default()
        };
        let saved = with(|one| one.weapons = vec![named.clone()]).unwrap();
        assert_eq!(saved.content.operatives[0].weapons[0].name, "Long lamp");
        // Also when it comes from a version that knows fewer fields.
        let read: SheetContent =
            serde_json::from_str(r#"{"operatives":[{"id":"a","name":"Medic"}]}"#).unwrap();
        assert_eq!(read.operatives, [profile("a", "Medic")]);
    }

    #[test]
    fn a_sheet_has_a_sensible_size() {
        assert!(with(|one| one.wounds = Some(99)).is_ok());
        assert!(with(|one| one.wounds = Some(100)).is_err());
        assert!(with(|one| one.page = "x".repeat(LONGEST_COST + 1)).is_err());
        assert!(with(|one| one.id = String::new()).is_err());
        let ruled = |count: usize, text: usize| {
            let rules = (0..count).map(|index| Rule {
                text: "x".repeat(text),
                ..rule(&index.to_string(), RuleKind::Ploy)
            });
            edit(SheetContent {
                operatives: vec![],
                rules: rules.collect(),
            })
            .checked()
        };
        assert!(ruled(1, LONGEST_RULE).is_ok());
        assert!(ruled(1, LONGEST_RULE + 1).is_err());
        assert!(ruled(MOST_RULES, 100).is_ok());
        assert!(ruled(MOST_RULES + 1, 100).is_err());
        assert!(ruled(MOST_RULES, LONGEST_RULE).is_err());
        let twice = vec![profile("a", "Medic"), profile("a", "Scout")];
        assert!(
            edit(SheetContent {
                operatives: twice,
                rules: vec![]
            })
            .checked()
            .is_err()
        );
    }

    #[test]
    fn operatives_and_weapons_only_have_rules_that_exist_and_fit() {
        let has = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        let all = ["ability", "action", "weapon", "ploy", "gone", "ability"];
        let one = Profile {
            rules: has(&all),
            weapons: vec![Weapon {
                name: "Long lamp".into(),
                rules: has(&all),
                ..Weapon::default()
            }],
            ..profile("a", "Medic")
        };
        let rules = vec![
            rule("ability", RuleKind::Ability),
            rule("action", RuleKind::Action),
            rule("weapon", RuleKind::Weapon),
            rule("ploy", RuleKind::Ploy),
        ];
        let operatives = vec![one, profile("b", "Scout")];
        let saved = edit(SheetContent { operatives, rules }).checked().unwrap();
        let content = saved.content;
        assert_eq!(content.operatives[0].rules, ["ability", "action"]);
        assert_eq!(content.operatives[0].weapons[0].rules, ["weapon"]);
        assert_eq!(content.who_has("weapon"), ["Medic"]);
        assert_eq!(content.rules[0].name, "Keeps the light");
        assert_eq!(
            content.rules[0].text,
            "Friends next to it\nsee in the dark."
        );
    }

    #[test]
    fn a_new_sheet_has_an_entry_for_each_role() {
        let team = [
            operative("Vesna", "Sniper", None),
            operative("Tam", "medic", None),
            operative("Ilse", "Medic", None),
            operative("Joss", "", None),
        ];
        let mut next = 0;
        let content = SheetContent::of(&team, || {
            next += 1;
            next.to_string()
        });
        let names: Vec<_> = content.operatives.iter().map(|one| &one.name).collect();
        assert_eq!(names, ["Sniper", "medic", "Joss"]);
    }

    #[test]
    fn an_operative_finds_its_entry() {
        let content = SheetContent {
            operatives: vec![profile("a", "Medic"), profile("b", "Vesna")],
            rules: vec![],
        };
        let found = |name, role, link| {
            let one = operative(name, role, link);
            content.profile_for(&one).map(|one| one.id.clone())
        };
        assert_eq!(found("Vesna", "medic", None).as_deref(), Some("a"));
        assert_eq!(found("vesna", "Sniper", None).as_deref(), Some("b"));
        assert_eq!(found("Vesna", "Medic", Some("b")).as_deref(), Some("b"));
        assert_eq!(found("Tam", "Medic", Some("gone")).as_deref(), Some("a"));
        assert_eq!(found("Tam", "", None), None);
    }

    #[test]
    fn only_its_owner_changes_a_sheet() {
        let sheet = Sheet {
            id: "sheet".into(),
            owner_id: "ansel".into(),
            name: "Lamp keepers".into(),
            content: SheetContent::default(),
            revision: 1,
            created_at: 0,
            updated_at: 0,
            removed_at: None,
        };
        assert!(sheet.can_be_changed_by("ansel"));
        assert!(!sheet.can_be_changed_by("bram"));
    }
}

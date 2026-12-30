use crate::as_text;
use crate::picture::{LONGEST_CAPTION, MOST_PICTURES, Picture};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// What a lore entry is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoreKind {
    /// A story of its own, about nothing else on this list.
    Story,
    Planet,
    Faction,
    Team,
    Operative,
    Character,
    Relic,
    Event,
}

impl LoreKind {
    pub const ALL: [Self; 8] = [
        Self::Story,
        Self::Planet,
        Self::Faction,
        Self::Team,
        Self::Operative,
        Self::Character,
        Self::Relic,
        Self::Event,
    ];

    /// The name of the kind, for the player to read.
    pub fn label(self) -> &'static str {
        match self {
            Self::Story => "Story",
            Self::Planet => "Planet",
            Self::Faction => "Faction",
            Self::Team => "Kill team",
            Self::Operative => "Operative",
            Self::Character => "Character",
            Self::Relic => "Relic",
            Self::Event => "Event",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// Every player in the campaign can see it.
    Public,
    /// Only the author can see it, and the player it is shared with, if any.
    Private,
}

/// What a link in a lore entry leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    Faction,
    Team,
    Operative,
    /// Another lore entry.
    Entry,
    /// A star system in the galaxy or one of its planets, by its address.
    Place,
}

/// A link from a lore entry to something in the same campaign. It has no name, so that it gives
/// nothing away to a player who may not see where it leads.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LoreLink {
    pub kind: LinkKind,
    pub id: String,
}

/// Who held a relic from some time on, until the next one did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holding {
    /// A faction, a kill team or an operative of the same campaign.
    pub kind: LinkKind,
    pub id: String,
    /// The time of the game after which they had it, or 0 for before the first game.
    pub since: i64,
}

/// A lore entry in a list, with only the beginning of its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoreSummary {
    pub id: String,
    pub author_id: String,
    pub kind: LoreKind,
    pub title: String,
    pub opening: String,
    pub visibility: Visibility,
    /// Only those that the player may follow.
    #[serde(default, with = "as_text")]
    pub links: Vec<LoreLink>,
    /// Its place in the chronicle, or nothing if it is only in the codex. It comes right after the
    /// games that were reported until this time, so 0 is before the first one.
    pub chronicle_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoreEntry {
    pub id: String,
    pub campaign_id: String,
    pub author_id: String,
    pub kind: LoreKind,
    pub title: String,
    pub body: String,
    pub visibility: Visibility,
    /// Only a private entry can have one.
    pub shared_with_id: Option<String>,
    #[serde(default, with = "as_text")]
    pub links: Vec<LoreLink>,
    /// As in [`LoreSummary`].
    pub chronicle_at: Option<i64>,
    /// Who held it, the first one first. Only a relic can have them.
    #[serde(default, with = "as_text")]
    pub holders: Vec<Holding>,
    /// The first one leads the entry.
    #[serde(default, with = "as_text")]
    pub pictures: Vec<Picture>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl LoreEntry {
    /// Everyone who sees an entry can edit it, but only its author decides who that is.
    pub fn readers_can_be_changed_by(&self, user_id: &str) -> bool {
        self.author_id == user_id
    }
}

/// What players decide about a lore entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoreEdit {
    pub kind: LoreKind,
    pub title: String,
    pub body: String,
    pub visibility: Visibility,
    #[serde(default)]
    pub shared_with_id: Option<String>,
    #[serde(default)]
    pub links: Vec<LoreLink>,
    #[serde(default)]
    pub chronicle_at: Option<i64>,
    /// Only counts for a relic.
    #[serde(default)]
    pub holders: Vec<Holding>,
    #[serde(default)]
    pub pictures: Vec<Picture>,
    /// The `updated_at` of the entry that the player changed, or nothing for a new entry.
    #[serde(default)]
    pub seen_at: Option<i64>,
}

/// How many letters the title of an entry can have.
pub const LONGEST_TITLE: usize = 100;
/// How many letters the text of an entry can have.
pub const LONGEST_LORE: usize = 20_000;
/// How many links an entry can have.
pub const MOST_LINKS: usize = 30;
/// How many times a relic can change hands.
pub const MOST_HOLDINGS: usize = 50;
/// The end of the year 9999. Later times do not come from a game.
const LAST_TIME: i64 = 253_402_300_799;

impl LoreEdit {
    /// The edit without spaces around its texts and without repeated links, or what is wrong with
    /// it, for the player to read. Whether the links, the pictures and the other player exist is
    /// for the server to find out.
    pub fn checked(self) -> Result<Self, &'static str> {
        let title = self.title.trim().to_owned();
        let body = self.body.trim().to_owned();
        if title.is_empty() {
            return Err("The title is missing.");
        }
        if title.chars().count() > LONGEST_TITLE {
            return Err("The title can have at most 100 letters.");
        }
        if body.is_empty() {
            return Err("The text is missing.");
        }
        if body.chars().count() > LONGEST_LORE {
            return Err("The text can have at most 20000 letters.");
        }
        let shared_with_id = self.shared_with_id.filter(|id| !id.is_empty());
        if shared_with_id.is_some() && self.visibility == Visibility::Public {
            return Err("Only a private entry is shared with one player.");
        }
        let mut links = self.links;
        let mut seen = HashSet::new();
        links.retain(|link| seen.insert(link.clone()));
        if links.len() > MOST_LINKS {
            return Err("An entry can have at most 30 links.");
        }
        let mut holders = self.holders;
        if self.kind != LoreKind::Relic {
            holders.clear();
        }
        if holders.len() > MOST_HOLDINGS {
            return Err("A relic can change hands at most 50 times.");
        }
        let holds = |kind| {
            matches!(
                kind,
                LinkKind::Faction | LinkKind::Team | LinkKind::Operative
            )
        };
        if !holders.iter().all(|one| holds(one.kind)) {
            return Err("Only a faction, a kill team or an operative can hold a relic.");
        }
        let mut times = holders.iter().map(|one| one.since).chain(self.chronicle_at);
        if !times.all(|time| (0..=LAST_TIME).contains(&time)) {
            return Err("Choose a place in the chronicle.");
        }
        holders.sort_by_key(|one| one.since);
        let mut pictures = self.pictures;
        let mut seen = HashSet::new();
        pictures.retain(|picture| seen.insert(picture.id.clone()));
        if pictures.len() > MOST_PICTURES {
            return Err("A story can have at most 10 pictures.");
        }
        for picture in &mut pictures {
            picture.about = picture.about.trim().to_owned();
            if picture.about.chars().count() > LONGEST_CAPTION {
                return Err("What a picture shows can have at most 200 letters.");
            }
        }
        Ok(Self {
            title,
            body,
            shared_with_id,
            links,
            holders,
            pictures,
            ..self
        })
    }
}

/// How many letters and words of a search count.
const LONGEST_SEARCH: usize = 100;
const MOST_WORDS: usize = 8;

/// The words that a player searches for, each in the ways to write it that a text can have once
/// the database made its letters small. SQLite only does that to the letters from A to Z, so
/// `água` has to find `Água` too.
pub fn search_words(text: &str) -> Vec<Vec<String>> {
    let text: String = text.chars().take(LONGEST_SEARCH).collect();
    let words = text.split_whitespace().take(MOST_WORDS);
    let ways = words.map(|word| {
        let small = word.to_lowercase();
        let mut letters = small.chars();
        let first = letters.next().into_iter().flat_map(char::to_uppercase);
        let name: String = first.chain(letters).collect();
        let mut ways = vec![
            small.clone(),
            name.to_ascii_lowercase(),
            small.to_uppercase().to_ascii_lowercase(),
        ];
        ways.dedup();
        ways
    });
    ways.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit() -> LoreEdit {
        LoreEdit {
            kind: LoreKind::Story,
            title: " The Cold Lamp ".into(),
            body: "\nIt burns\n\nwithout heat. ".into(),
            visibility: Visibility::Public,
            shared_with_id: None,
            links: vec![],
            chronicle_at: None,
            holders: vec![],
            pictures: vec![],
            seen_at: None,
        }
    }

    fn link(id: &str) -> LoreLink {
        LoreLink {
            kind: LinkKind::Place,
            id: id.into(),
        }
    }

    #[test]
    fn an_entry_needs_a_title_and_a_text_of_a_sensible_length() {
        let checked = edit().checked().unwrap();
        assert_eq!(checked.title, "The Cold Lamp");
        assert_eq!(checked.body, "It burns\n\nwithout heat.");
        let titled = |title: String| LoreEdit { title, ..edit() }.checked();
        assert!(titled("é".repeat(LONGEST_TITLE)).is_ok());
        assert!(titled("é".repeat(LONGEST_TITLE + 1)).is_err());
        assert!(titled(" ".into()).is_err());
        let told = |body: String| LoreEdit { body, ..edit() }.checked();
        assert!(told("é".repeat(LONGEST_LORE)).is_ok());
        assert!(told("é".repeat(LONGEST_LORE + 1)).is_err());
        assert!(told("\n".into()).is_err());
    }

    #[test]
    fn only_a_private_entry_is_shared_with_someone() {
        let shared = |visibility, with: &str| {
            let shared_with_id = Some(with.to_owned());
            LoreEdit {
                visibility,
                shared_with_id,
                ..edit()
            }
            .checked()
        };
        assert!(shared(Visibility::Private, "bram").is_ok());
        assert!(shared(Visibility::Public, "bram").is_err());
        assert_eq!(shared(Visibility::Public, "").unwrap().shared_with_id, None);
    }

    #[test]
    fn each_link_counts_once() {
        let linked = |links| LoreEdit { links, ..edit() }.checked();
        let twice = linked(vec![link("one"), link("two"), link("one")]).unwrap();
        assert_eq!(twice.links, [link("one"), link("two")]);
        let many = |count: usize| (0..count).map(|id| link(&id.to_string())).collect();
        assert!(linked(many(MOST_LINKS)).is_ok());
        assert!(linked(many(MOST_LINKS + 1)).is_err());
    }

    #[test]
    fn only_a_relic_has_holders_in_the_order_of_their_time() {
        let holding = |kind, id: &str, since| Holding {
            kind,
            id: id.into(),
            since,
        };
        let held = |kind, holders| {
            LoreEdit {
                kind,
                holders,
                ..edit()
            }
            .checked()
        };
        let team = |id, since| holding(LinkKind::Team, id, since);
        let all = vec![team("two", 5), team("one", 0), team("three", 5)];
        let relic = held(LoreKind::Relic, all.clone()).unwrap();
        let ids: Vec<_> = relic.holders.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(ids, ["one", "two", "three"]);
        assert_eq!(held(LoreKind::Story, all).unwrap().holders, []);
        assert!(held(LoreKind::Relic, vec![holding(LinkKind::Entry, "lamp", 0)]).is_err());
        assert!(held(LoreKind::Relic, vec![team("one", -1)]).is_err());
        let many = |count| vec![team("one", 0); count];
        assert!(held(LoreKind::Relic, many(MOST_HOLDINGS)).is_ok());
        assert!(held(LoreKind::Relic, many(MOST_HOLDINGS + 1)).is_err());
    }

    #[test]
    fn an_entry_has_a_few_pictures_with_short_captions() {
        let picture = |id: &str, about: &str| Picture {
            id: id.into(),
            about: about.into(),
            width: 4,
            height: 3,
        };
        let with = |pictures| LoreEdit { pictures, ..edit() }.checked();
        let twice = vec![picture("one", " The lamp\n"), picture("one", "Again")];
        assert_eq!(with(twice).unwrap().pictures, [picture("one", "The lamp")]);
        let many = |count: usize| (0..count).map(|id| picture(&id.to_string(), "")).collect();
        assert!(with(many(MOST_PICTURES)).is_ok());
        assert!(with(many(MOST_PICTURES + 1)).is_err());
        let about = |count| vec![picture("one", &"é".repeat(count))];
        assert!(with(about(LONGEST_CAPTION)).is_ok());
        assert!(with(about(LONGEST_CAPTION + 1)).is_err());
    }

    #[test]
    fn a_place_in_the_chronicle_is_a_time() {
        let placed = |chronicle_at| {
            LoreEdit {
                chronicle_at,
                ..edit()
            }
            .checked()
        };
        assert!(placed(None).is_ok());
        assert!(placed(Some(0)).is_ok());
        assert!(placed(Some(-1)).is_err());
        assert!(placed(Some(i64::MAX)).is_err());
    }

    #[test]
    fn a_search_finds_words_however_they_are_written() {
        assert_eq!(search_words("  Cold LAMP "), [["cold"], ["lamp"]]);
        assert_eq!(search_words("ÁGUA"), [["água", "Água"]]);
        assert_eq!(search_words("órfã"), [["órfã", "Órfã", "ÓrfÃ"]]);
        assert!(search_words(" \n ").is_empty());
        assert_eq!(search_words(&"a ".repeat(60)).len(), MOST_WORDS);
    }
}

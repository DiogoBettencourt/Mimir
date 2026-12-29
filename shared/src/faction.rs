use serde::{Deserialize, Serialize};

/// What kill teams fight for. Players hold planets, and factions only have a part in the story.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Faction {
    pub id: String,
    pub campaign_id: String,
    pub name: String,
    /// As in CSS: `#rrggbb`.
    pub colour: String,
}

/// The names and colours of the factions that a campaign starts with.
const STARTERS: [(&str, &str); 4] = [
    ("Ashen Concord", "#ffa42e"),
    ("Lantern Host", "#58b2ff"),
    ("Rust Synod", "#ff5f50"),
    ("Thornborn", "#83da5c"),
];

/// The factions for a new campaign. Each gets an ID from `new_id`.
pub fn starter_factions<E>(
    campaign_id: &str,
    mut new_id: impl FnMut() -> Result<String, E>,
) -> Result<Vec<Faction>, E> {
    let factions = STARTERS.into_iter().map(|(name, colour)| {
        Ok(Faction {
            id: new_id()?,
            campaign_id: campaign_id.to_owned(),
            name: name.to_owned(),
            colour: colour.to_owned(),
        })
    });
    factions.collect()
}

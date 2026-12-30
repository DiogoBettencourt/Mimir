use serde::{Deserialize, Serialize};

/// A picture of a lore entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub id: String,
    /// What it shows, in the words of a player. Can be empty.
    #[serde(default)]
    pub about: String,
    /// In pixels. The server knows these and does not rely on what an edit says.
    pub width: u32,
    pub height: u32,
}

/// A picture in storage, whether or not a lore entry has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredPicture {
    pub id: String,
    pub campaign_id: String,
    pub added_by_id: String,
    pub added_at: i64,
    pub width: u32,
    pub height: u32,
    /// When the server noticed that no entry has it.
    pub unused_since: Option<i64>,
}

/// How many pictures an entry can have.
pub const MOST_PICTURES: usize = 10;
/// How many letters can say what a picture shows.
pub const LONGEST_CAPTION: usize = 200;
/// How many pixels the longer side of a picture can have. The app makes larger ones smaller.
pub const PICTURE_SIDE: u32 = 1600;
/// How many bytes the file of a picture can have.
pub const LARGEST_PICTURE: usize = 1_500_000;

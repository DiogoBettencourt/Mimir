//! Types and game rules shared by Mimir's crates.
//!
//! The records have the same fields as the database tables in `api/migrations`.

mod access;
mod as_json;
mod as_text;
mod campaign;
mod change;
mod chronicle;
mod deeds;
mod error;
mod faction;
mod game;
mod health;
mod lore;
mod mission;
mod picture;
mod planet;
mod sheet;
mod team;
mod terrain;
mod war;

pub use access::{
    Invite, InviteGuess, JoinRequest, Joined, NewInvite, OpenInvite, Session, SignInProblem,
};
pub use campaign::{
    Campaign, CampaignDetails, CampaignEdit, Membership, NewCampaign, Player, Template, User,
};
pub use change::{Change, ChangeAction, ChangeKind, ChangeSummary};
pub use chronicle::{Chapter, chronicle, last_game};
pub use deeds::{Deeds, Fate, Fighter};
pub use error::{ApiError, ErrorCode};
pub use faction::{Faction, FactionEdit, ICON_SIDE, Sign, starter_factions};
pub use game::{Battle, BattleReport, GamePlan, NextGame, Outcome};
pub use health::Health;
pub use lore::{
    Holding, LONGEST_LORE, LONGEST_TITLE, LinkKind, LoreEdit, LoreEntry, LoreKind, LoreLink,
    LoreSummary, MOST_HOLDINGS, MOST_LINKS, Visibility, search_words,
};
pub use mission::{
    LARGEST_BOARD, LONGEST_TERM, Layout, LibraryChange, MOST_OBJECTIVES, MOST_PLACED, MOST_TURNS,
    MOST_ZONES, Mission, MissionChoice, MissionContent, MissionEdit, MissionKind, MissionSummary,
    Placed, PlayedMission, SMALLEST_BOARD, Terms, Zone, ZoneSide,
};
pub use picture::{
    LARGEST_PICTURE, LONGEST_CAPTION, MOST_PICTURES, PICTURE_SIDE, Picture, StoredPicture,
};
pub use planet::{Planet, PlanetKind};
pub use sheet::{
    HIGHEST_STAT, LONGEST_COST, LONGEST_NOTE, LONGEST_RULE, NewSheet, Profile, Rule, RuleKind,
    Sheet, SheetChoice, SheetContent, SheetDetails, SheetEdit, SheetSummary, SheetUse,
    SheetVersion, VersionSummary, Weapon,
};
pub use team::{LONGEST_LINE, LONGEST_STORY, Operative, OperativeEdit, Ships, Team, TeamEdit};
pub use terrain::{
    INCH, LONGEST_SIDE, Length, MOST_CORNERS, MOST_PIECES, Point, Shape, Size, Terrain,
    TerrainContent, TerrainEdit, turned,
};
pub use war::{NewWar, War, WarCampaign, WarDetails, WarEdit, WarPlayer};

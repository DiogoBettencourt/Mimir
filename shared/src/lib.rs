//! Types and game rules shared by Mimir's crates.
//!
//! The records have the same fields as the database tables in `api/migrations`.

mod access;
mod campaign;
mod error;
mod health;
mod lore;
mod map;
mod planet;

pub use access::{Invite, InviteGuess, NewInvite, OpenInvite, Session, SignInProblem};
pub use campaign::{Campaign, CampaignDetails, Membership, Player, Template, User};
pub use error::{ApiError, ErrorCode};
pub use health::Health;
pub use lore::{LoreEntry, LoreKind, LoreSummary, Visibility};
pub use map::{CampaignMap, Faction, Route, System};
pub use planet::{Planet, PlanetKind};

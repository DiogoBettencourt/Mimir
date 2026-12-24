//! What each player may see. Everything that belongs to a campaign goes through here.
//!
//! Whatever a player may not see is answered as if it did not exist, so that nobody learns that
//! there is something to look for.

use crate::error::{self, Result};
use shared::{LoreEntry, LoreSummary, User};
use worker::{D1Database, D1PreparedStatement};

/// A player in a campaign. Only [`Member::find`] makes one, so code that has a `Member` can rely
/// on the check.
pub struct Member {
    user_id: String,
    campaign_id: String,
}

/// Which lore entries the player `?2` may see in the campaign `?1`. Every query for lore uses it,
/// and adds its own conditions after it.
const VISIBLE_LORE: &str = "campaign_id = ?1
    AND (visibility = 'public' OR author_id = ?2 OR shared_with_id = ?2)";

impl Member {
    /// Gives the same error for a campaign of others as for one that does not exist.
    pub async fn find(database: &D1Database, user: &User, campaign_id: &str) -> Result<Self> {
        let found: Option<String> = database
            .prepare("SELECT campaign_id FROM memberships WHERE campaign_id = ? AND user_id = ?")
            .bind(&[campaign_id.into(), (&user.id).into()])?
            .first(Some("campaign_id"))
            .await?;
        Ok(Self {
            user_id: user.id.clone(),
            campaign_id: found.ok_or_else(error::not_found)?,
        })
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn campaign_id(&self) -> &str {
        &self.campaign_id
    }

    /// Prepares a query for what all members may see. The campaign is `?1`.
    pub fn query(&self, database: &D1Database, sql: &str) -> worker::Result<D1PreparedStatement> {
        database.prepare(sql).bind(&[(&self.campaign_id).into()])
    }

    /// The lore that the player may see, without the texts.
    pub async fn lore(&self, database: &D1Database) -> Result<Vec<LoreSummary>> {
        let sql = format!(
            "SELECT id, author_id, kind, title, visibility, updated_at FROM lore_entries
             WHERE {VISIBLE_LORE} ORDER BY updated_at DESC, id"
        );
        let values = [(&self.campaign_id).into(), (&self.user_id).into()];
        let found = database.prepare(sql).bind(&values)?.all().await?;
        Ok(found.results()?)
    }

    /// One lore entry, if the player may see it.
    pub async fn lore_entry(&self, database: &D1Database, id: &str) -> Result<LoreEntry> {
        let values = [
            (&self.campaign_id).into(),
            (&self.user_id).into(),
            id.into(),
        ];
        database
            .prepare(format!(
                "SELECT * FROM lore_entries WHERE {VISIBLE_LORE} AND id = ?3"
            ))
            .bind(&values)?
            .first(None)
            .await?
            .ok_or_else(error::not_found)
    }
}

//! What each player may see. Everything that belongs to a War or a campaign goes through here.
//!
//! Whatever a player may not see is answered as if it did not exist, so that nobody learns that
//! there is something to look for.

use crate::change::{self, Row};
use crate::error::{self, Result};
use shared::{ChangeKind, LinkKind, LoreEntry, LoreLink, LoreSummary, User, search_words};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, D1PreparedStatement};

/// A player in a War. Only [`WarMember::find`] makes one, so code that has one can rely on the check.
pub struct WarMember {
    user_id: String,
    war_id: String,
}

impl WarMember {
    /// Gives the same error for a War of others as for one that does not exist.
    pub async fn find(database: &D1Database, user: &User, war_id: &str) -> Result<Self> {
        let found: Option<String> = database
            .prepare("SELECT war_id FROM war_players WHERE war_id = ? AND user_id = ?")
            .bind(&[war_id.into(), (&user.id).into()])?
            .first(Some("war_id"))
            .await?;
        Ok(Self {
            user_id: user.id.clone(),
            war_id: found.ok_or_else(error::not_found)?,
        })
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn war_id(&self) -> &str {
        &self.war_id
    }
}

/// A player of a War, and one of its campaigns. Only [`Member::find`] makes one, so code that has a
/// `Member` can rely on the check. Whoever has not joined the campaign only looks at it, which
/// `for_member` sees to.
pub struct Member {
    user_id: String,
    campaign_id: String,
    /// The War of the campaign.
    war_id: String,
    has_joined: bool,
}

/// How many letters of an entry a list shows.
const OPENING: usize = 160;

/// Which lore entries the player `?2` may read, of those in campaigns that they may see.
macro_rules! readable_lore {
    () => {
        "(visibility = 'public' OR author_id = ?2 OR shared_with_id = ?2)"
    };
}

/// Which lore entries the player `?2` may see in the campaign `?1`. Every query for lore uses it,
/// and adds its own conditions after it.
macro_rules! visible_lore {
    () => {
        concat!("campaign_id = ?1 AND ", readable_lore!())
    };
}

/// The links of a lore entry, without those to entries that the player may not see or that are
/// gone. Not even their number tells that there is something hidden.
const VISIBLE_LINKS: &str = concat!(
    "(SELECT json_group_array(json(link.value)) FROM json_each(lore_entries.links) AS link
      WHERE link.value ->> 'kind' <> 'entry' OR EXISTS (
          SELECT 1 FROM lore_entries WHERE ",
    visible_lore!(),
    " AND lore_entries.id = link.value ->> 'id'
      )) AS links"
);

const VISIBLE_LORE: &str = visible_lore!();

/// Which lore entries the player `?2` may see in all campaigns of the War `?1`.
const VISIBLE_LORE_OF_WAR: &str = concat!(
    "campaign_id IN (SELECT id FROM campaigns WHERE war_id = ?1) AND ",
    readable_lore!()
);

impl Member {
    /// Gives the same error for a campaign of others as for one that does not exist.
    pub async fn find(database: &D1Database, user: &User, campaign_id: &str) -> Result<Self> {
        #[derive(serde::Deserialize)]
        struct Found {
            war_id: String,
            /// 1 or 0, because SQLite has no other yes and no.
            has_joined: u8,
        }
        let found: Option<Found> = database
            .prepare(
                "SELECT campaigns.war_id, EXISTS (
                     SELECT 1 FROM memberships
                     WHERE campaign_id = campaigns.id AND user_id = war_players.user_id
                 ) AS has_joined
                 FROM campaigns JOIN war_players ON war_players.war_id = campaigns.war_id
                 WHERE campaigns.id = ? AND war_players.user_id = ?",
            )
            .bind(&[campaign_id.into(), (&user.id).into()])?
            .first(None)
            .await?;
        let found = found.ok_or_else(error::not_found)?;
        Ok(Self {
            user_id: user.id.clone(),
            campaign_id: campaign_id.to_owned(),
            war_id: found.war_id,
            has_joined: found.has_joined == 1,
        })
    }

    /// Whether the player takes part, and does not only look at it.
    pub fn has_joined(&self) -> bool {
        self.has_joined
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn campaign_id(&self) -> &str {
        &self.campaign_id
    }

    pub fn war_id(&self) -> &str {
        &self.war_id
    }

    /// Prepares a query for what every player of the War may see. The campaign is `?1`.
    pub fn query(&self, database: &D1Database, sql: &str) -> worker::Result<D1PreparedStatement> {
        database.prepare(sql).bind(&[(&self.campaign_id).into()])
    }

    /// Prepares a query for what all campaigns of the War share. The War is `?1`.
    pub fn shared_query(
        &self,
        database: &D1Database,
        sql: &str,
    ) -> worker::Result<D1PreparedStatement> {
        database.prepare(sql).bind(&[(&self.war_id).into()])
    }

    /// The lore that the player may see, without the whole texts. With a search, only entries that
    /// have all of its words in the title or the text.
    pub async fn lore(&self, database: &D1Database, search: &str) -> Result<Vec<LoreSummary>> {
        let mut values: Vec<JsValue> = vec![(&self.campaign_id).into(), (&self.user_id).into()];
        let mut found = String::new();
        for ways in search_words(search) {
            let ways = ways.into_iter().map(|way| {
                values.push(way.into());
                let way = values.len();
                format!("instr(lower(title), ?{way}) OR instr(lower(body), ?{way})")
            });
            let ways: Vec<_> = ways.collect();
            found += &format!(" AND ({})", ways.join(" OR "));
        }
        let sql = format!(
            "SELECT id, author_id, kind, title, substr(body, 1, {OPENING}) AS opening, visibility,
                 {VISIBLE_LINKS}, chronicle_at, created_at, updated_at
             FROM lore_entries WHERE {VISIBLE_LORE}{found} ORDER BY updated_at DESC, id"
        );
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
                "SELECT id, campaign_id, author_id, kind, title, body, visibility, shared_with_id,
                     {VISIBLE_LINKS}, chronicle_at, holders, pictures, created_at, updated_at
                 FROM lore_entries WHERE {VISIBLE_LORE} AND id = ?3"
            ))
            .bind(&values)?
            .first(None)
            .await?
            .ok_or_else(error::not_found)
    }

    /// One lore entry as the player sees it, and its row. Only for saving it: never tell the player
    /// about links that the row has and the entry does not.
    pub async fn lore_entry_with_row(
        &self,
        database: &D1Database,
        id: &str,
    ) -> Result<(LoreEntry, Row)> {
        let seen = self.lore_entry(database, id).await?;
        let row = change::row(database, self, ChangeKind::LoreEntry, id).await?;
        Ok((seen, row.ok_or_else(error::not_found)?))
    }

    /// Whether an entry that the player may see has a picture.
    pub async fn sees_picture(
        &self,
        database: &D1Database,
        entry: &str,
        picture: &str,
    ) -> Result<bool> {
        let values = [
            (&self.campaign_id).into(),
            (&self.user_id).into(),
            entry.into(),
            picture.into(),
        ];
        let found: Option<String> = database
            .prepare(format!(
                "SELECT lore_entries.id FROM lore_entries, json_each(lore_entries.pictures) AS one
                 WHERE {VISIBLE_LORE} AND lore_entries.id = ?3 AND one.value ->> 'id' = ?4"
            ))
            .bind(&values)?
            .first(Some("id"))
            .await?;
        Ok(found.is_some())
    }

    /// The title of an entry that the player may see and that links to something, or that says it
    /// held a relic. In all campaigns of the War, because they share what entries link to.
    pub async fn lore_about(
        &self,
        database: &D1Database,
        kind: LinkKind,
        id: &str,
    ) -> Result<Option<String>> {
        let link = LoreLink {
            kind,
            id: id.to_owned(),
        };
        let names = |list: &str| {
            format!(
                "EXISTS (SELECT 1 FROM json_each(lore_entries.{list}) AS one
                     WHERE one.value ->> 'kind' = ?3 ->> 'kind'
                         AND one.value ->> 'id' = ?3 ->> 'id')"
            )
        };
        let sql = format!(
            "SELECT title FROM lore_entries WHERE {VISIBLE_LORE_OF_WAR} AND ({} OR {})
             ORDER BY updated_at DESC, id LIMIT 1",
            names("links"),
            names("holders"),
        );
        let link = serde_json::to_string(&link).map_err(worker::Error::from)?;
        let values = [(&self.war_id).into(), (&self.user_id).into(), link.into()];
        let statement = database.prepare(sql).bind(&values)?;
        Ok(statement.first(Some("title")).await?)
    }

    /// Those of the links that lead to something that the player may see.
    pub async fn known_links(
        &self,
        database: &D1Database,
        links: &[LoreLink],
    ) -> Result<Vec<LoreLink>> {
        if links.is_empty() {
            return Ok(Vec::new());
        }
        let there = |table: &str| {
            format!(
                "EXISTS (SELECT 1 FROM {table} WHERE war_id = ?4
                     AND {table}.id = link.value ->> 'id')"
            )
        };
        let sql = format!(
            "SELECT link.value ->> 'kind' AS kind, link.value ->> 'id' AS id
             FROM json_each(?3) AS link
             WHERE CASE link.value ->> 'kind'
                 WHEN 'faction' THEN {}
                 WHEN 'team' THEN {}
                 WHEN 'operative' THEN {}
                 -- Whether that is an address is checked where entries are read.
                 WHEN 'place' THEN 1
                 WHEN 'entry' THEN EXISTS (SELECT 1 FROM lore_entries
                     WHERE {VISIBLE_LORE} AND lore_entries.id = link.value ->> 'id')
             END ORDER BY link.key",
            there("factions"),
            there("teams"),
            there("operatives"),
        );
        let text = serde_json::to_string(links).map_err(worker::Error::from)?;
        let values = [
            (&self.campaign_id).into(),
            (&self.user_id).into(),
            text.into(),
            (&self.war_id).into(),
        ];
        let found = database.prepare(sql).bind(&values)?.all().await?;
        Ok(found.results()?)
    }
}

//! Writing the lore of a campaign. Every player can edit what they see, and only the author decides
//! who sees it. What a player may see is in [`crate::access`].

use crate::access::Member;
use crate::change::{self, Step, columns};
use crate::error::{Result, conflict, invalid};
use crate::picture;
use crate::team::done;
use crate::{now, secret};
use ::galaxy::place::Place;
use shared::{ChangeKind, Holding, LinkKind, LoreEdit, LoreEntry, LoreLink};
use worker::{D1Database, Request, Response};

/// Reads what a player decided about an entry of `author`. Leaves out links to what is gone in the
/// meantime or what the player may not see, without a word about which it was.
async fn read(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    author: &str,
) -> Result<LoreEdit> {
    let edit: LoreEdit = request
        .json()
        .await
        .map_err(|_| invalid("An entry needs a kind, a title, a text and who can read it."))?;
    let mut edit = edit.checked().map_err(invalid)?;
    if let Some(other) = &edit.shared_with_id {
        let known = database
            .prepare("SELECT user_id FROM memberships WHERE campaign_id = ? AND user_id = ?")
            .bind(&[member.campaign_id().into(), other.into()])?
            .first::<String>(Some("user_id"))
            .await?;
        if known.is_none() || other == author {
            return Err(invalid("Share it with another player of this campaign."));
        }
    }
    edit.links = member.known_links(database, &edit.links).await?;
    let is_place = |link: &LoreLink| link.id.parse::<Place>().is_ok();
    edit.links
        .retain(|link| link.kind != LinkKind::Place || is_place(link));
    let held_by = |one: &Holding| LoreLink {
        kind: one.kind,
        id: one.id.clone(),
    };
    let holders: Vec<_> = edit.holders.iter().map(held_by).collect();
    let known = member.known_links(database, &holders).await?;
    edit.holders.retain(|one| known.contains(&held_by(one)));
    Ok(edit)
}

pub async fn add(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let edit = read(request, database, member, member.user_id()).await?;
    let by = Some(member.user_id());
    let pictures = picture::known(database, member, &edit.pictures, &[], by).await?;
    let now = now();
    let entry = LoreEntry {
        id: secret::random()?,
        campaign_id: member.campaign_id().to_owned(),
        author_id: member.user_id().to_owned(),
        kind: edit.kind,
        title: edit.title,
        body: edit.body,
        visibility: edit.visibility,
        shared_with_id: edit.shared_with_id,
        links: edit.links,
        chronicle_at: edit.chronicle_at,
        holders: edit.holders,
        pictures,
        created_at: now,
        updated_at: now,
    };
    let step = Step::add(ChangeKind::LoreEntry, &entry.id, columns(&entry)?);
    change::apply(database, member, vec![step]).await?;
    Ok(Response::from_json(&entry)?)
}

pub async fn edit(
    request: &mut Request,
    database: &D1Database,
    member: &Member,
    id: &str,
) -> Result<Response> {
    // Only what the player may see gets any further.
    let (old, row) = member.lore_entry_with_row(database, id).await?;
    let edit = read(request, database, member, &old.author_id).await?;
    if edit.seen_at != Some(old.updated_at) {
        return Err(conflict(
            "Someone else changed this while you were writing. Copy your text, then open it again.",
        ));
    }
    let readers = (edit.visibility, &edit.shared_with_id);
    if readers != (old.visibility, &old.shared_with_id)
        && !old.readers_can_be_changed_by(member.user_id())
    {
        return Err(invalid("Only its author decides who can read this."));
    }
    let by = Some(member.user_id());
    let pictures = picture::known(database, member, &edit.pictures, &old.pictures, by).await?;
    let whole: LoreEntry =
        serde_json::from_value(row.clone().into()).map_err(worker::Error::from)?;
    let new = LoreEntry {
        kind: edit.kind,
        title: edit.title,
        body: edit.body,
        visibility: edit.visibility,
        shared_with_id: edit.shared_with_id,
        links: merged(&whole.links, &old.links, edit.links, id),
        chronicle_at: edit.chronicle_at,
        holders: edit.holders,
        pictures,
        ..old
    };
    let step = Step::edit(ChangeKind::LoreEntry, id, row, columns(&new)?);
    change::apply(database, member, step.into_iter().collect()).await?;
    done()
}

/// The links of an entry after an edit. The player could not see some of the links, so these stay
/// without a word about them.
fn merged(all: &[LoreLink], seen: &[LoreLink], chosen: Vec<LoreLink>, own: &str) -> Vec<LoreLink> {
    let hidden = |link: &&LoreLink| link.kind == LinkKind::Entry && !seen.contains(link);
    let kept = all
        .iter()
        .filter(|link| hidden(link) || chosen.contains(link));
    let mut links: Vec<LoreLink> = kept.cloned().collect();
    for link in chosen {
        let is_itself = link.kind == LinkKind::Entry && link.id == own;
        if !is_itself && !links.contains(&link) {
            links.push(link);
        }
    }
    links
}

pub async fn remove(database: &D1Database, member: &Member, id: &str) -> Result<Response> {
    member.lore_entry(database, id).await?;
    change::remove(database, member, ChangeKind::LoreEntry, id).await?;
    done()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(kind: LinkKind, id: &str) -> LoreLink {
        LoreLink {
            kind,
            id: id.into(),
        }
    }

    #[test]
    fn an_edit_keeps_the_links_that_the_player_cannot_see() {
        let secret = link(LinkKind::Entry, "secret");
        let planet = link(LinkKind::Place, "planet");
        let entry = link(LinkKind::Entry, "entry");
        let all = [secret.clone(), planet.clone(), entry.clone()];
        let seen = [planet.clone(), entry.clone()];
        // Nothing changed, so nothing moves either.
        assert_eq!(merged(&all, &seen, seen.to_vec(), "own"), all);
        let team = link(LinkKind::Team, "team");
        let own = link(LinkKind::Entry, "own");
        assert_eq!(
            merged(&all, &seen, vec![team.clone(), entry.clone(), own], "own"),
            [secret, entry, team]
        );
    }
}

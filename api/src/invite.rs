//! Invite codes, which let players bring in new ones.

use crate::error::{self, Result};
use crate::{now, secret};
use shared::{JoinRequest, Joined, NewInvite, OpenInvite};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Request, Response, ResponseBuilder};

/// 30 days, so that a group that plays once a week has time to use it.
const SECONDS: i64 = 30 * 24 * 60 * 60;

/// Digits and letters, without the letters that are easily taken for something else.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// More than any code has.
const LONGEST: usize = 200;

/// A missing campaign as the database wants it. The queries compare with `IS`, which also finds
/// the codes that belong to none.
fn or_null(campaign_id: Option<&str>) -> JsValue {
    campaign_id.map_or(JsValue::NULL, JsValue::from)
}

/// The codes that still work, for one campaign or for none. Everyone who may see them can cancel
/// them too: the members of the campaign, or for none every player.
pub async fn list(database: &D1Database, campaign_id: Option<&str>) -> Result<Response> {
    let invites: Vec<OpenInvite> = database
        .prepare(
            "SELECT invites.id, invites.hint, users.name AS created_by, invites.expires_at
             FROM invites JOIN users ON users.id = invites.created_by_id
             WHERE invites.used_by_id IS NULL AND invites.expires_at > ?
                 AND invites.campaign_id IS ?
             ORDER BY invites.created_at DESC, invites.id",
        )
        .bind(&[(now() as f64).into(), or_null(campaign_id)])?
        .all()
        .await?
        .results()?;
    Ok(Response::from_json(&invites)?)
}

/// Creates a code. This is the only time that anyone sees it.
pub async fn create(
    database: &D1Database,
    user_id: &str,
    campaign_id: Option<&str>,
) -> Result<Response> {
    let code = to_code(secret::bytes()?);
    let now = now();
    let expires_at = now + SECONDS;
    database
        .prepare(
            "INSERT INTO invites (id, code_hash, hint, created_by_id, created_at, expires_at, campaign_id)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&[
            secret::random()?.into(),
            hash(&code).into(),
            code[..4].into(),
            user_id.into(),
            (now as f64).into(),
            (expires_at as f64).into(),
            or_null(campaign_id),
        ])?
        .run()
        .await?;
    Ok(Response::from_json(&NewInvite { code, expires_at })?)
}

/// Cancels a code that nobody has used yet.
pub async fn cancel(
    database: &D1Database,
    campaign_id: Option<&str>,
    id: &str,
) -> Result<Response> {
    let cancelled: Option<String> = database
        .prepare("DELETE FROM invites WHERE id = ? AND campaign_id IS ? AND used_by_id IS NULL RETURNING id")
        .bind(&[id.into(), or_null(campaign_id)])?
        .first(Some("id"))
        .await?;
    if cancelled.is_none() {
        return Err(error::missing("This code is already used or cancelled."));
    }
    Ok(ResponseBuilder::new().with_status(204).empty())
}

/// Brings a player with an account into the campaign of a code.
pub async fn accept(
    request: &mut Request,
    database: &D1Database,
    user_id: &str,
) -> Result<Response> {
    let JoinRequest { code } = request
        .json()
        .await
        .map_err(|_| error::invalid("Enter a campaign code."))?;
    let joined = match code.len() <= LONGEST {
        true => join(database, user_id, &code).await?,
        false => None,
    };
    let campaign_id = joined.ok_or_else(|| {
        error::missing("This campaign code does not work. It may be mistyped, used or expired.")
    })?;
    Ok(Response::from_json(&Joined { campaign_id })?)
}

/// Uses a code to join its campaign and the War of that, and returns the campaign. Does not use up the code of a
/// campaign that the player is already in, nor one that leads into no campaign.
///
/// A new account has already used its code to get in, so that also counts.
pub async fn join(
    database: &D1Database,
    user_id: &str,
    code: &str,
) -> worker::Result<Option<String>> {
    let values = [user_id.into(), hash(code).into(), (now() as f64).into()];
    // They run as one transaction, so two players cannot both use the code.
    let use_up = "UPDATE invites SET used_by_id = ?1, used_at = ?3
         WHERE code_hash = ?2 AND used_by_id IS NULL AND expires_at > ?3
             AND campaign_id IS NOT NULL AND NOT EXISTS (
                 SELECT 1 FROM memberships
                 WHERE memberships.campaign_id = invites.campaign_id AND user_id = ?1
             )";
    let enter = "INSERT INTO memberships (campaign_id, user_id, joined_at)
         SELECT campaign_id, ?1, ?3 FROM invites
         WHERE code_hash = ?2 AND used_by_id = ?1 AND campaign_id IS NOT NULL
         ON CONFLICT DO NOTHING";
    let enter_war = "INSERT INTO war_players (war_id, user_id, joined_at)
         SELECT campaigns.war_id, ?1, ?3 FROM invites
         JOIN campaigns ON campaigns.id = invites.campaign_id
         WHERE invites.code_hash = ?2 AND invites.used_by_id = ?1
         ON CONFLICT DO NOTHING";
    let find = "SELECT memberships.campaign_id FROM invites
         JOIN memberships ON memberships.campaign_id = invites.campaign_id
         WHERE invites.code_hash = ?2 AND memberships.user_id = ?1 AND ?3 > 0";
    let statements =
        [use_up, enter_war, enter, find].map(|sql| database.prepare(sql).bind(&values));
    let statements = statements.into_iter().collect::<worker::Result<_>>()?;
    let results = database.batch(statements).await?;
    let found: Option<Joined> = results[3].results()?.pop();
    Ok(found.map(|joined| joined.campaign_id))
}

/// 16 letters, which is 80 random bits, in groups that are easy to read out.
fn to_code(random: [u8; 32]) -> String {
    let letters: Vec<char> = random[..16]
        .iter()
        .map(|byte| char::from(LETTERS[usize::from(byte % 32)]))
        .collect();
    let groups: Vec<String> = letters
        .chunks(4)
        .map(|group| group.iter().collect())
        .collect();
    groups.join("-")
}

/// The hash of a code, however the player typed it: in small letters, without the dashes, or
/// with a letter that looks like a digit.
pub fn hash(code: &str) -> String {
    let plain: String = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| match letter.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            letter => letter,
        })
        .collect();
    secret::hash(&plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_readable() {
        assert_eq!(to_code([255; 32]), "ZZZZ-ZZZZ-ZZZZ-ZZZZ");
        assert_eq!(
            to_code(std::array::from_fn(|i| i as u8)),
            "0123-4567-89AB-CDEF"
        );
    }

    #[test]
    fn a_code_works_however_it_is_typed() {
        let code = hash("A1B0-C2D3-E4F5-G6H7");
        assert_eq!(hash(" alboc2d3 e4f5g6h7"), code);
        assert_ne!(hash("A1B0-C2D3-E4F5-G6H8"), code);
    }
}

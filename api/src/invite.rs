//! Invite codes, which let players bring in new ones.

use crate::error::{self, Result};
use crate::{now, secret, session};
use shared::{NewInvite, OpenInvite};
use worker::{Env, Request, Response, ResponseBuilder};

/// 30 days, so that a group that plays once a week has time to use it.
const SECONDS: i64 = 30 * 24 * 60 * 60;

/// Digits and letters, without the letters that are easily taken for something else.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The codes that still work. Every player can see and cancel all of them.
pub async fn list(request: &Request, env: &Env) -> Result<Response> {
    let database = env.d1("DB")?;
    session::user(request, &database).await?;
    let invites: Vec<OpenInvite> = database
        .prepare(
            "SELECT invites.id, invites.hint, users.name AS created_by, invites.expires_at
             FROM invites JOIN users ON users.id = invites.created_by_id
             WHERE invites.used_by_id IS NULL AND invites.expires_at > ?
             ORDER BY invites.created_at DESC, invites.id",
        )
        .bind(&[(now() as f64).into()])?
        .all()
        .await?
        .results()?;
    Ok(Response::from_json(&invites)?)
}

/// Creates a code. This is the only time that anyone sees it.
pub async fn create(request: &Request, env: &Env) -> Result<Response> {
    let database = env.d1("DB")?;
    let user = session::user(request, &database).await?;
    let code = to_code(secret::bytes()?);
    let now = now();
    let expires_at = now + SECONDS;
    database
        .prepare(
            "INSERT INTO invites (id, code_hash, hint, created_by_id, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&[
            secret::random()?.into(),
            hash(&code).into(),
            code[..4].into(),
            user.id.into(),
            (now as f64).into(),
            (expires_at as f64).into(),
        ])?
        .run()
        .await?;
    Ok(Response::from_json(&NewInvite { code, expires_at })?)
}

/// Cancels a code that nobody has used yet.
pub async fn cancel(request: &Request, env: &Env, id: &str) -> Result<Response> {
    let database = env.d1("DB")?;
    session::user(request, &database).await?;
    let cancelled: Option<String> = database
        .prepare("DELETE FROM invites WHERE id = ? AND used_by_id IS NULL RETURNING id")
        .bind(&[id.into()])?
        .first(Some("id"))
        .await?;
    if cancelled.is_none() {
        return Err(error::missing("This code is already used or cancelled."));
    }
    Ok(ResponseBuilder::new().with_status(204).empty())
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

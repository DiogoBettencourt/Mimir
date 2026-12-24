//! Which player a request comes from.

use crate::error::{self, Result};
use crate::{cookie, now, secret};
use shared::User;
use worker::{D1Database, D1PreparedStatement, Request};

/// 30 days, after which the player signs in again.
const SECONDS: i64 = 30 * 24 * 60 * 60;

/// The player who is signed in, or an error if nobody is.
pub async fn user(request: &Request, database: &D1Database) -> Result<User> {
    let token = cookie::get(request, cookie::SESSION)?.ok_or_else(error::signed_out)?;
    database
        .prepare(
            "SELECT users.* FROM sessions JOIN users ON users.id = sessions.user_id
             WHERE sessions.token_hash = ? AND sessions.expires_at > ?",
        )
        .bind(&[secret::hash(&token).into(), (now() as f64).into()])?
        .first(None)
        .await?
        .ok_or_else(error::signed_out)
}

/// Starts a session, and returns the cookie for it. Also removes sessions that have expired.
pub async fn start(database: &D1Database, user_id: &str) -> worker::Result<String> {
    let token = secret::random()?;
    let now = now();
    let statements = vec![
        database
            .prepare("DELETE FROM sessions WHERE expires_at <= ?")
            .bind(&[(now as f64).into()])?,
        database
            .prepare(
                "INSERT INTO sessions (token_hash, user_id, created_at, expires_at)
                 VALUES (?, ?, ?, ?)",
            )
            .bind(&[
                secret::hash(&token).into(),
                user_id.into(),
                (now as f64).into(),
                ((now + SECONDS) as f64).into(),
            ])?,
    ];
    database.batch(statements).await?;
    Ok(cookie::set(cookie::SESSION, &token, SECONDS))
}

/// Ends the session of this browser, if it has one.
pub fn end(
    request: &Request,
    database: &D1Database,
) -> worker::Result<Option<D1PreparedStatement>> {
    cookie::get(request, cookie::SESSION)?
        .map(|token| {
            database
                .prepare("DELETE FROM sessions WHERE token_hash = ?")
                .bind(&[secret::hash(&token).into()])
        })
        .transpose()
}

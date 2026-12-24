//! Signing in without Discord, to try things out on a developer's own computer.
//!
//! `build.rs` leaves this file out of every other build. The page prints a new code in the
//! terminal of the server, so only someone who can see that terminal can use it.

use crate::error::Result;
use crate::{now, secret, session};
use std::cell::RefCell;
use worker::{D1Database, Env, Request, Response, ResponseBuilder, console_log};

const SECONDS: i64 = 10 * 60;

/// The tests look for this text in the finished server.
const PAGE: &str = r#"<!doctype html>
<html lang="en">
<meta name="viewport" content="width=device-width">
<title>Mimir debug sign-in</title>
<h1>Mimir debug sign-in</h1>
<p>The terminal that runs the server shows a code. It works once, for 10 minutes.</p>
<form method="post">
<p><label>Code <input name="code" autocomplete="off" required></label></p>
<p><label>Player <input name="name" value="Debug" maxlength="32" required></label></p>
<p><button>Sign in</button></p>
</form>
"#;

struct Code {
    hash: String,
    expires_at: i64,
}

thread_local! {
    /// Only the last code works. It is gone when the server stops.
    static CODE: RefCell<Option<Code>> = const { RefCell::new(None) };
}

/// Whether the server runs on the computer of the person who asks. Cloudflare never passes on a
/// request for these addresses.
pub fn is_local(request: &Request) -> bool {
    let url = request.url();
    url.is_ok_and(|url| matches!(url.host_str(), Some("localhost" | "127.0.0.1")))
}

/// Prints a new code and shows the form for it.
pub fn page() -> Result<Response> {
    let code = &secret::random()?[..12];
    CODE.set(Some(Code {
        hash: secret::hash(code),
        expires_at: now() + SECONDS,
    }));
    console_log!("Debug code: {code}");
    Ok(Response::from_html(PAGE)?)
}

/// Signs in as the player with this name, who gets an account if there is none. A wrong code
/// leads back to the form, with a new code.
pub async fn sign_in(request: &mut Request, env: &Env) -> Result<Response> {
    let form = request.form_data().await?;
    let field = |name| form.get_field(name).unwrap_or_default().trim().to_owned();
    let (code, name) = (field("code"), field("name"));
    let valid = CODE
        .take()
        .is_some_and(|right| right.hash == secret::hash(&code) && right.expires_at > now());
    let response = ResponseBuilder::new().with_status(303);
    if !valid || name.is_empty() {
        let response = response.with_header("Location", "/api/auth/debug")?;
        return Ok(response.empty());
    }
    let database = env.d1("DB")?;
    let id = account(&database, &name).await?;
    Ok(response
        .with_header("Location", "/")?
        .with_header("Set-Cookie", &session::start(&database, &id).await?)?
        .empty())
}

async fn account(database: &D1Database, name: &str) -> worker::Result<String> {
    // Discord's IDs are numbers, so this is nobody's.
    let discord_id = format!("debug:{name}");
    let id: Option<String> = database
        .prepare(
            "INSERT INTO users (id, discord_id, name, created_at) VALUES (?, ?, ?, ?)
             ON CONFLICT (discord_id) DO UPDATE SET name = excluded.name RETURNING id",
        )
        .bind(&[
            secret::random()?.into(),
            discord_id.into(),
            name.into(),
            (now() as f64).into(),
        ])?
        .first(Some("id"))
        .await?;
    id.ok_or_else(|| worker::Error::RustError("the account was not saved".to_owned()))
}

//! Mimir's server: a Cloudflare Worker that answers every request under `/api/`.
//!
//! Cloudflare serves all other addresses from the built `web` files, without running this code.

mod cookie;
mod discord;
mod error;
mod invite;
mod secret;
mod session;
mod sign_in;

use error::Result;
use shared::Health;
use worker::{Context, Date, Env, Method, Request, Response, event};

#[event(fetch)]
async fn fetch(mut request: Request, env: Env, _context: Context) -> worker::Result<Response> {
    let response = match respond(&mut request, &env).await {
        Ok(response) => response,
        Err(error) => error.into_response()?,
    };
    // The answers depend on who asks and change at any time.
    response.headers().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn respond(request: &mut Request, env: &Env) -> Result<Response> {
    let method = request.method();
    // Browsers say which website a request comes from, and no website can change that. The
    // cookies have a rule against other websites too, but it leaves out subdomains.
    if method != Method::Get
        && request.headers().get("Sec-Fetch-Site")?.as_deref() != Some("same-origin")
    {
        return Err(error::forbidden());
    }

    let path = request.path();
    let parts: Vec<&str> = path.split('/').skip(2).collect();
    match (method, parts.as_slice()) {
        (Method::Get, ["health"]) => health(env).await,
        (Method::Get, ["me"]) => me(request, env).await,
        (Method::Post, ["auth", "discord"]) => sign_in::start(request, env).await,
        (Method::Get, ["auth", "callback"]) => sign_in::callback(request, env).await,
        (Method::Post, ["auth", "sign-out"]) => sign_in::sign_out(request, env).await,
        (Method::Get, ["invites"]) => invite::list(request, env).await,
        (Method::Post, ["invites"]) => invite::create(request, env).await,
        (Method::Delete, ["invites", id]) => invite::cancel(request, env, id).await,
        _ => Err(error::not_found()),
    }
}

/// Checks that the Worker runs and that its database has tables.
async fn health(env: &Env) -> Result<Response> {
    env.d1("DB")?
        .prepare("SELECT id FROM users LIMIT 1")
        .run()
        .await?;
    Ok(Response::from_json(&Health { ok: true })?)
}

/// The account of the player who asks.
async fn me(request: &Request, env: &Env) -> Result<Response> {
    let user = session::user(request, &env.d1("DB")?).await?;
    Ok(Response::from_json(&user)?)
}

/// The time in whole seconds since 1970, as in the database.
fn now() -> i64 {
    (Date::now().as_millis() / 1000) as i64
}

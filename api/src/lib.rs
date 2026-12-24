//! Mimir's server: a Cloudflare Worker that answers every request under `/api/`.
//!
//! Cloudflare serves all other addresses from the built `web` files, without running this code.

mod error;

use error::Result;
use serde::Serialize;
use worker::{Context, Env, Method, Request, Response, event};

#[event(fetch)]
async fn fetch(request: Request, env: Env, _context: Context) -> worker::Result<Response> {
    match respond(&request, &env).await {
        Ok(response) => Ok(response),
        Err(error) => error.into_response(),
    }
}

async fn respond(request: &Request, env: &Env) -> Result<Response> {
    let path = request.path();
    let parts: Vec<&str> = path.split('/').skip(2).collect();
    match (request.method(), parts.as_slice()) {
        (Method::Get, ["health"]) => health(env).await,
        _ => Err(error::not_found()),
    }
}

#[derive(Serialize)]
struct Health {
    ok: bool,
}

/// Checks that the Worker runs and that its database has tables.
async fn health(env: &Env) -> Result<Response> {
    env.d1("DB")?
        .prepare("SELECT id FROM users LIMIT 1")
        .run()
        .await?;
    Ok(Response::from_json(&Health { ok: true })?)
}

//! Mimir's server: a Cloudflare Worker that answers every request under `/api/`.
//!
//! Cloudflare serves all other addresses from the built `web` files, without running this code.

mod access;
mod campaign;
mod change;
mod cookie;
#[cfg(debug_login)]
mod debug;
mod discord;
mod error;
mod faction;
mod galaxy;
mod game;
mod invite;
mod jpeg;
mod library;
mod lore;
mod picture;
mod secret;
mod session;
mod sheet;
mod sign_in;
mod team;
mod war;

use access::{Member, WarMember};
use error::Result;
use library::Kind;
use shared::{Health, User};
use worker::{
    Context, D1Database, Date, Env, Method, Request, Response, ResponseBuilder, ScheduleContext,
    ScheduledEvent, event,
};

#[event(fetch)]
async fn fetch(mut request: Request, env: Env, _context: Context) -> worker::Result<Response> {
    let response = match respond(&mut request, &env).await {
        Ok(response) => response,
        Err(error) => error.into_response()?,
    };
    // The answers depend on who asks and change at any time. Only a picture says otherwise.
    if !response.headers().has("Cache-Control")? {
        response.headers().set("Cache-Control", "no-store")?;
    }
    Ok(response)
}

/// Runs once a day, as `wrangler.toml` says.
#[event(scheduled)]
async fn scheduled(_event: ScheduledEvent, env: Env, _context: ScheduleContext) {
    if let Err(error) = picture::clean_up(&env).await {
        error.log();
    }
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
    #[cfg(debug_login)]
    if parts == ["auth", "debug"] && debug::is_local(request) {
        return match method {
            Method::Post => debug::sign_in(request, env).await,
            _ => debug::page(),
        };
    }
    match (&method, parts.as_slice()) {
        (Method::Get, ["health"]) => health(env).await,
        (Method::Post, ["auth", "discord"]) => sign_in::start(request, env).await,
        (Method::Get, ["auth", "callback"]) => sign_in::callback(request, env).await,
        (Method::Post, ["auth", "sign-out"]) => sign_in::sign_out(request, env).await,
        // Only what is above works without an account.
        parts => {
            let database = env.d1("DB")?;
            let user = session::user(request, &database).await?;
            for_user(request, parts.1, env, &database, &user).await
        }
    }
}

async fn for_user(
    request: &mut Request,
    parts: &[&str],
    env: &Env,
    database: &D1Database,
    user: &User,
) -> Result<Response> {
    match (&request.method(), parts) {
        (Method::Get, ["me"]) => Ok(Response::from_json(user)?),
        (Method::Get, ["invites"]) => invite::list(database, None).await,
        (Method::Post, ["invites"]) => invite::create(database, &user.id, None).await,
        (Method::Delete, ["invites", id]) => invite::cancel(database, None, id).await,
        (Method::Post, ["join"]) => invite::accept(request, database, &user.id).await,
        (Method::Get, ["wars"]) => war::list(database, user).await,
        (Method::Post, ["wars"]) => war::create(request, database, user).await,
        (_, ["wars", id, rest @ ..]) => {
            let member = WarMember::find(database, user, id).await?;
            for_war_member(request, rest, database, &member).await
        }
        (_, ["sheets", rest @ ..]) => sheet::respond(request, rest, database, user).await,
        (_, ["terrain", rest @ ..]) => {
            library::respond(request, rest, database, user, Kind::Terrain).await
        }
        (_, ["missions", rest @ ..]) => {
            library::respond(request, rest, database, user, Kind::Mission).await
        }
        (_, ["campaigns", id, rest @ ..]) => {
            let member = Member::find(database, user, id).await?;
            for_member(request, rest, env, database, &member).await
        }
        _ => Err(error::not_found()),
    }
}

/// Answers requests about one War. The parts are what follows its ID.
async fn for_war_member(
    request: &mut Request,
    parts: &[&str],
    database: &D1Database,
    member: &WarMember,
) -> Result<Response> {
    let war = Some(member.war_id());
    match (&request.method(), parts) {
        (Method::Get, []) => war::details(database, member).await,
        (Method::Patch, []) => war::edit(request, database, member).await,
        (Method::Get, ["invites"]) => invite::list(database, war).await,
        (Method::Post, ["invites"]) => invite::create(database, member.user_id(), war).await,
        (Method::Delete, ["invites", id]) => invite::cancel(database, war, id).await,
        _ => Err(error::not_found()),
    }
}

/// Answers requests about one campaign. The parts are what follows its ID.
///
/// Every player of the War may look at it, so whatever is not a `GET` needs the check in here.
async fn for_member(
    request: &mut Request,
    parts: &[&str],
    env: &Env,
    database: &D1Database,
    member: &Member,
) -> Result<Response> {
    let method = request.method();
    if (&method, parts) == (&Method::Post, &["join"]) {
        return campaign::join(database, member).await;
    }
    if method != Method::Get && !member.has_joined() {
        return Err(error::not_joined());
    }
    match (&method, parts) {
        (Method::Get, []) => campaign::details(database, member).await,
        (Method::Patch, []) => campaign::edit(request, database, member).await,
        (Method::Get, ["changes"]) => {
            let changes = change::list(database, member, &request.url()?).await?;
            Ok(Response::from_json(&changes)?)
        }
        (Method::Post, ["changes", id, "undo"]) => {
            change::undo(database, member, id).await?;
            Ok(ResponseBuilder::new().with_status(204).empty())
        }
        (Method::Put, ["next-games"]) => game::plan(request, database, member).await,
        (Method::Delete, ["next-games", id]) => game::call_off(database, member, id).await,
        (Method::Put, ["next-games", id, "mission"]) => {
            library::choose(request, database, member, id).await
        }
        (Method::Post, ["battles"]) => game::report(request, database, member).await,
        (Method::Put, ["battles", id]) => game::correct(request, database, member, id).await,
        (Method::Delete, ["battles", id]) => game::withdraw(database, member, id).await,
        (Method::Get, ["battles", id, "mission"]) => game::mission(database, member, id).await,
        (Method::Put, ["battles", id, "confirmation"]) => {
            game::confirm(request, database, member, id).await
        }
        (Method::Delete, ["battles", id, "confirmation"]) => {
            game::unconfirm(database, member, id).await
        }
        (Method::Post, ["factions"]) => faction::add(request, database, member).await,
        (Method::Put, ["factions", id]) => faction::edit(request, database, member, id).await,
        (Method::Delete, ["factions", id]) => faction::remove(database, member, id).await,
        (Method::Get, ["factions", id, "icons", icon]) => {
            picture::show_icon(request, env, database, member, id, icon).await
        }
        (Method::Post, ["teams"]) => team::add(request, database, member).await,
        (Method::Put, ["teams", id]) => team::edit(request, database, member, id).await,
        (Method::Delete, ["teams", id]) => team::remove(database, member, id).await,
        (Method::Post, ["teams", id, "operatives"]) => {
            team::add_operative(request, database, member, id).await
        }
        (Method::Put, ["teams", id, "sheet"]) => sheet::choose(request, database, member, id).await,
        (Method::Delete, ["teams", id, "sheet"]) => sheet::leave(database, member, id).await,
        (Method::Put, ["operatives", id]) => {
            team::edit_operative(request, database, member, id).await
        }
        (Method::Delete, ["operatives", id]) => team::remove_operative(database, member, id).await,
        (Method::Get, ["galaxy"]) => galaxy::list(database, member).await,
        (Method::Post, ["galaxy"]) => galaxy::add(request, database, member).await,
        (Method::Delete, ["galaxy", number]) => galaxy::take_back(database, member, number).await,
        (Method::Get, ["lore"]) => {
            let url = request.url()?;
            let mut words = url.query_pairs();
            let search = words.find_map(|(key, value)| (key == "search").then_some(value));
            let found = member.lore(database, &search.unwrap_or_default()).await?;
            Ok(Response::from_json(&found)?)
        }
        (Method::Post, ["lore"]) => lore::add(request, database, member).await,
        (Method::Put, ["lore", id]) => lore::edit(request, database, member, id).await,
        (Method::Delete, ["lore", id]) => lore::remove(database, member, id).await,
        (Method::Get, ["lore", id]) => Ok(Response::from_json(
            &member.lore_entry(database, id).await?,
        )?),
        (Method::Get, ["lore", entry, "pictures", id]) => {
            picture::show(request, env, database, member, entry, id).await
        }
        (Method::Post, ["pictures"]) => picture::add(request, env, database, member).await,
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

/// The time in whole seconds since 1970, as in the database.
fn now() -> i64 {
    (Date::now().as_millis() / 1000) as i64
}

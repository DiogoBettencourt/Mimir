//! Signing in with Discord, and out again.
//!
//! The browser leaves for Discord and comes back with a code. A cookie remembers the attempt in
//! between, so that only the browser that started it can finish it.

use crate::discord::{self, Person};
use crate::error::Result;
use crate::{cookie, invite, now, secret, session};
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use shared::SignInProblem;
use worker::{
    D1Database, Env, Request, Response, ResponseBuilder, Url, console_error, console_warn,
};

/// How long the player can take on Discord's page.
const ATTEMPT_SECONDS: i64 = 10 * 60;

/// More than any code has. A longer one might not fit in a cookie.
const LONGEST_CODE: usize = 200;

/// How often someone without an account can try a code in `GUESS_SECONDS`.
const GUESSES: i32 = 5;
const GUESS_SECONDS: i64 = 60 * 60;

/// Leads the browser to Discord. The form can contain an invite code.
pub async fn start(request: &mut Request, env: &Env) -> Result<Response> {
    let invite = match request.form_data().await {
        Ok(form) => form.get_field("invite").unwrap_or_default(),
        Err(_) => String::new(),
    };
    let invite = invite.trim();
    if invite.len() > LONGEST_CODE {
        return Ok(back_to_sign_in(SignInProblem::InviteRefused)?);
    }
    Ok(leave(request, env, invite).or_else(|error| {
        console_error!("{error}");
        back_to_sign_in(SignInProblem::Failed)
    })?)
}

fn leave(request: &Request, env: &Env, invite: &str) -> worker::Result<Response> {
    let attempt = Attempt {
        state: secret::random()?,
        verifier: secret::random()?,
        invite: (!invite.is_empty()).then(|| invite.to_owned()),
    };
    let page = discord::page(
        env,
        &callback_address(request)?,
        &attempt.state,
        &secret::hash(&attempt.verifier),
    )?;
    let cookie = cookie::set(cookie::SIGN_IN, &attempt.to_text(), ATTEMPT_SECONDS);
    redirect(page.as_str(), &[cookie])
}

/// Where Discord leads the browser after `start`. Always ends on a screen of the app.
pub async fn callback(request: &Request, env: &Env) -> Result<Response> {
    let response = match finish(request, env).await {
        Ok(session) => redirect("/", &[session, cookie::clear(cookie::SIGN_IN)]),
        Err(Failure::Problem(problem)) => back_to_sign_in(problem),
        Err(Failure::Fault(error)) => {
            console_error!("{error}");
            back_to_sign_in(SignInProblem::Failed)
        }
    };
    Ok(response?)
}

pub async fn sign_out(request: &Request, env: &Env) -> Result<Response> {
    if let Some(end) = session::end(request, &env.d1("DB")?)? {
        end.run().await?;
    }
    Ok(ResponseBuilder::new()
        .with_status(204)
        .with_header("Set-Cookie", &cookie::clear(cookie::SESSION))?
        .empty())
}

enum Failure {
    Problem(SignInProblem),
    Fault(worker::Error),
}

impl<E: Into<worker::Error>> From<E> for Failure {
    fn from(error: E) -> Self {
        Self::Fault(error.into())
    }
}

/// Returns the cookie of the new session.
async fn finish(request: &Request, env: &Env) -> std::result::Result<String, Failure> {
    let url = request.url()?;
    let value = |name: &str| {
        url.query_pairs()
            .find_map(|(key, value)| (key == name).then(|| value.into_owned()))
    };
    let attempt = cookie::get(request, cookie::SIGN_IN)?
        .and_then(|text| Attempt::from_text(&text))
        .filter(|attempt| value("state").as_ref() == Some(&attempt.state))
        .ok_or(Failure::Problem(SignInProblem::Expired))?;
    let Some(code) = value("code") else {
        let error = value("error").unwrap_or_default();
        if error == "access_denied" {
            return Err(Failure::Problem(SignInProblem::Cancelled));
        }
        console_warn!("Discord refused to sign someone in: {error:?}");
        return Err(Failure::Problem(SignInProblem::Failed));
    };

    let back = callback_address(request)?;
    let person = discord::person(env, &back, &code, &attempt.verifier).await?;
    let database = env.d1("DB")?;
    let user_id = match known(&database, &person).await? {
        Some(id) => id,
        None => {
            let invite = attempt
                .invite
                .as_deref()
                .ok_or(Failure::Problem(SignInProblem::InviteNeeded))?;
            if !may_guess(&database, &person).await? {
                return Err(Failure::Problem(SignInProblem::TooManyGuesses));
            }
            admit(env, &database, &person, invite)
                .await?
                .ok_or(Failure::Problem(SignInProblem::InviteRefused))?
        }
    };
    if let Some(invite) = &attempt.invite {
        // Not every code leads into a campaign, and whoever has an account may sign in anyway.
        invite::join(&database, &user_id, invite).await?;
    }
    Ok(session::start(&database, &user_id).await?)
}

/// The ID of the player's account, if there is one. Also takes over the current name.
async fn known(database: &D1Database, person: &Person) -> worker::Result<Option<String>> {
    database
        .prepare("UPDATE users SET name = ? WHERE discord_id = ? RETURNING id")
        .bind(&[(&person.name).into(), (&person.id).into()])?
        .first(Some("id"))
        .await
}

/// Counts a try at a code, and says whether it is allowed.
async fn may_guess(database: &D1Database, person: &Person) -> worker::Result<bool> {
    let now = now();
    let statements = vec![
        database
            .prepare("DELETE FROM invite_guesses WHERE guessed_at <= ?")
            .bind(&[((now - GUESS_SECONDS) as f64).into()])?,
        database
            .prepare(
                "INSERT INTO invite_guesses (discord_id, guessed_at)
                 SELECT ?1, ?2
                 WHERE (SELECT count(*) FROM invite_guesses WHERE discord_id = ?1) < ?3
                 RETURNING discord_id",
            )
            .bind(&[(&person.id).into(), (now as f64).into(), GUESSES.into()])?,
    ];
    #[derive(serde::Deserialize)]
    struct Guess {}
    let results = database.batch(statements).await?;
    Ok(!results[1].results::<Guess>()?.is_empty())
}

/// Creates an account if the code is an unused invite code, or the setup code while there are no
/// accounts. Returns its ID.
///
/// The conditions are part of the statements, which run as one transaction. Two people who use
/// the same code at the same time therefore cannot both get in.
async fn admit(
    env: &Env,
    database: &D1Database,
    person: &Person,
    code: &str,
) -> worker::Result<Option<String>> {
    let id = secret::random()?;
    let now = now() as f64;
    let setup = is_setup_code(env, code);
    let code_hash = invite::hash(code);
    let statements = vec![
        database
            .prepare(
                "INSERT INTO users (id, discord_id, name, created_at)
                 SELECT ?1, ?2, ?3, ?4
                 WHERE (?5 AND NOT EXISTS (SELECT 1 FROM users)) OR EXISTS (
                     SELECT 1 FROM invites
                     WHERE code_hash = ?6 AND used_by_id IS NULL AND expires_at > ?4
                 )
                 ON CONFLICT (discord_id) DO NOTHING",
            )
            .bind(&[
                (&id).into(),
                (&person.id).into(),
                (&person.name).into(),
                now.into(),
                setup.into(),
                (&code_hash).into(),
            ])?,
        database
            .prepare(
                "UPDATE invites SET used_by_id = ?1, used_at = ?2
                 WHERE code_hash = ?3 AND EXISTS (SELECT 1 FROM users WHERE id = ?1)",
            )
            .bind(&[(&id).into(), now.into(), (&code_hash).into()])?,
    ];
    database.batch(statements).await?;
    // Finds the account too if the same person got in twice at the same time.
    known(database, person).await
}

fn is_setup_code(env: &Env, code: &str) -> bool {
    env.secret("SETUP_CODE").is_ok_and(|setup| {
        let setup = setup.to_string();
        let setup = setup.trim();
        // How long it takes to compare hashes says nothing about the code.
        !setup.is_empty() && secret::hash(setup) == secret::hash(code)
    })
}

/// What the browser remembers while the player is at Discord.
#[derive(Debug, PartialEq, Eq)]
struct Attempt {
    /// Comes back from Discord. It shows that this browser started the attempt.
    state: String,
    /// Discord gets its hash first, and wants to see it with the code.
    verifier: String,
    /// The code itself. If it were the hash, then the hashes in a backup would work as codes.
    invite: Option<String>,
}

impl Attempt {
    fn to_text(&self) -> String {
        let invite = BASE64_URL_SAFE_NO_PAD.encode(self.invite.as_deref().unwrap_or_default());
        format!("{}.{}.{invite}", self.state, self.verifier)
    }

    fn from_text(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let mut next = || parts.next().map(str::to_owned);
        let (state, verifier, invite) = (next()?, next()?, next()?);
        let invite = String::from_utf8(BASE64_URL_SAFE_NO_PAD.decode(invite).ok()?).ok()?;
        (!state.is_empty()).then_some(Self {
            state,
            verifier,
            invite: Some(invite).filter(|invite| !invite.is_empty()),
        })
    }
}

/// Discord only accepts addresses that are entered in its developer portal.
fn callback_address(request: &Request) -> worker::Result<String> {
    let mut url: Url = request.url()?;
    url.set_path("/api/auth/callback");
    url.set_query(None);
    Ok(url.into())
}

fn back_to_sign_in(problem: SignInProblem) -> worker::Result<Response> {
    let address = format!("/sign-in?problem={}", problem.code());
    redirect(&address, &[cookie::clear(cookie::SIGN_IN)])
}

fn redirect(address: &str, cookies: &[String]) -> worker::Result<Response> {
    let response = ResponseBuilder::new()
        .with_status(303)
        .with_header("Location", address)?
        .empty();
    for cookie in cookies {
        response.headers().append("Set-Cookie", cookie)?;
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::Attempt;

    #[test]
    fn an_attempt_survives_its_cookie() {
        for invite in [None, Some("a.code; é".to_owned())] {
            let attempt = Attempt {
                state: "state".into(),
                verifier: "verifier".into(),
                invite,
            };
            assert_eq!(Attempt::from_text(&attempt.to_text()), Some(attempt));
        }
        // Without a state, a callback without one would match.
        assert_eq!(Attempt::from_text("..Y29kZQ"), None);
        assert_eq!(Attempt::from_text("state"), None);
        assert_eq!(Attempt::from_text(""), None);
    }
}

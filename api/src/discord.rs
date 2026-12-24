//! Discord's side of signing in: <https://docs.discord.com/developers/topics/oauth2>.

use serde::Deserialize;
use worker::url::form_urlencoded::Serializer;
use worker::{Env, Error, Fetch, Headers, Method, Request, RequestInit, Response, Result, Url};

/// Discord asks every program to name itself in this form.
const USER_AGENT: &str = concat!(
    "DiscordBot (",
    env!("CARGO_PKG_REPOSITORY"),
    ", ",
    env!("CARGO_PKG_VERSION"),
    ")"
);

/// Who signed in.
pub struct Person {
    pub id: String,
    pub name: String,
}

/// The page where the player allows Mimir to see who they are.
pub fn page(env: &Env, back: &str, state: &str, challenge: &str) -> Result<Url> {
    let id = env.secret("DISCORD_CLIENT_ID")?.to_string();
    let values = [
        ("response_type", "code"),
        ("client_id", &id),
        // The ID and the name, without the email address.
        ("scope", "identify"),
        ("redirect_uri", back),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        // Only asks the player the first time.
        ("prompt", "none"),
    ];
    Ok(Url::parse_with_params(
        "https://discord.com/oauth2/authorize",
        values,
    )?)
}

/// Exchanges the code that Discord gave the browser for who the player is.
///
/// Discord's token is dropped afterwards, because Mimir needs nothing else from Discord.
pub async fn person(env: &Env, back: &str, code: &str, verifier: &str) -> Result<Person> {
    #[derive(Deserialize)]
    struct Token {
        access_token: String,
    }
    #[derive(Deserialize)]
    struct User {
        id: String,
        username: String,
        /// The name that others see, if the player chose one.
        global_name: Option<String>,
    }

    let form = Serializer::new(String::new())
        .append_pair("grant_type", "authorization_code")
        .append_pair("client_id", &env.secret("DISCORD_CLIENT_ID")?.to_string())
        .append_pair(
            "client_secret",
            &env.secret("DISCORD_CLIENT_SECRET")?.to_string(),
        )
        .append_pair("code", code)
        .append_pair("redirect_uri", back)
        .append_pair("code_verifier", verifier)
        .finish();
    let headers = Headers::new();
    headers.set("Content-Type", "application/x-www-form-urlencoded")?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_body(Some(form.into()));
    let token: Token = ask("oauth2/token", headers, init).await?.json().await?;

    let headers = Headers::new();
    headers.set("Authorization", &format!("Bearer {}", token.access_token))?;
    let user: User = ask("users/@me", headers, RequestInit::new())
        .await?
        .json()
        .await?;
    Ok(Person {
        id: user.id,
        name: user
            .global_name
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(user.username),
    })
}

async fn ask(address: &str, headers: Headers, mut init: RequestInit) -> Result<Response> {
    headers.set("User-Agent", USER_AGENT)?;
    init.with_headers(headers);
    let request = Request::new_with_init(&format!("https://discord.com/api/v10/{address}"), &init)?;
    let response = Fetch::Request(request).send().await?;
    match response.status_code() {
        200 => Ok(response),
        // Without the body, which could repeat a secret in the log.
        status => Err(Error::RustError(format!(
            "Discord answered {address} with {status}"
        ))),
    }
}

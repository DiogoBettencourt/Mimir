//! Requests to the API.

use gloo_net::http::{Request, Response};
use serde::de::DeserializeOwned;
use shared::{ApiError, ErrorCode, User};

/// Why a request has no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The API answered with an error.
    Refused(ApiError),
    /// There was no answer, or one that did not come from the API.
    NoAnswer,
}

impl Problem {
    /// For the player to read.
    pub fn message(&self) -> String {
        match self {
            Self::Refused(error) => error.message.clone(),
            Self::NoAnswer => {
                "The server did not answer. Check your connection and try again.".to_owned()
            }
        }
    }
}

/// Loads something from an address under `/api/`.
pub async fn get<T: DeserializeOwned>(address: &str) -> Result<T, Problem> {
    let response = Request::get(&format!("/api/{address}"))
        .send()
        .await
        .map_err(|_| Problem::NoAnswer)?;
    let response = check(response).await?;
    response.json().await.map_err(|_| Problem::NoAnswer)
}

/// Asks for a change that has no result.
async fn post(address: &str) -> Result<(), Problem> {
    let response = Request::post(&format!("/api/{address}"))
        .send()
        .await
        .map_err(|_| Problem::NoAnswer)?;
    check(response).await.map(|_| ())
}

async fn check(response: Response) -> Result<Response, Problem> {
    if response.ok() {
        return Ok(response);
    }
    let error = response.json().await.map_err(|_| Problem::NoAnswer)?;
    Err(Problem::Refused(error))
}

/// The account of the player, or `None` if nobody is signed in.
pub async fn account() -> Result<Option<User>, Problem> {
    match get("me").await {
        Ok(user) => Ok(Some(user)),
        Err(Problem::Refused(error)) if error.code == ErrorCode::SignedOut => Ok(None),
        Err(problem) => Err(problem),
    }
}

pub async fn sign_out() -> Result<(), Problem> {
    post("auth/sign-out").await
}

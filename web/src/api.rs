//! Requests to the API.

use gloo_net::http::Request;
use serde::de::DeserializeOwned;
use shared::ApiError;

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
    if response.ok() {
        response.json().await.map_err(|_| Problem::NoAnswer)
    } else {
        let error = response.json().await.map_err(|_| Problem::NoAnswer)?;
        Err(Problem::Refused(error))
    }
}

use serde::{Deserialize, Serialize};

/// The body of every error response from the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    pub code: ErrorCode,
    /// For the player to read.
    pub message: String,
}

/// What went wrong, for the code that handles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    NotFound,
    /// What the player sent cannot be used, such as an empty name.
    Invalid,
    /// Something else was changed in the meantime or stands in the way.
    Conflict,
    /// The player is not signed in, or no longer.
    SignedOut,
    /// The request did not come from the app itself, or the player has to join the campaign first.
    Forbidden,
    /// A fault in the server. Its cause is only in the server's log.
    Internal,
}

impl ErrorCode {
    /// The HTTP status of the response.
    pub fn status(self) -> u16 {
        match self {
            Self::NotFound => 404,
            Self::Invalid => 400,
            Self::Conflict => 409,
            Self::SignedOut => 401,
            Self::Forbidden => 403,
            Self::Internal => 500,
        }
    }
}

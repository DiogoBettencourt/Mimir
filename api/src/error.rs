use shared::{ApiError, ErrorCode};
use worker::{Response, console_error};

pub type Result<T> = std::result::Result<T, Error>;

/// Why a request failed. Every variant becomes a response with an [`ApiError`].
pub enum Error {
    /// Something the player is told about.
    Expected(ApiError),
    /// A fault, such as a failed database query. The player only learns that there was one,
    /// because the details can contain hidden content.
    Fault(worker::Error),
}

/// For anything that does not exist or that the player may not know about.
pub fn not_found() -> Error {
    missing("There is nothing at this address.")
}

/// Like `not_found`, with a message that says what is missing.
pub fn missing(message: &str) -> Error {
    Error::Expected(ApiError {
        code: ErrorCode::NotFound,
        message: message.to_owned(),
    })
}

/// For something that the player sent and that cannot be used.
pub fn invalid(message: &str) -> Error {
    Error::Expected(ApiError {
        code: ErrorCode::Invalid,
        message: message.to_owned(),
    })
}

/// For a change that something else stands in the way of.
pub fn conflict(message: &str) -> Error {
    Error::Expected(ApiError {
        code: ErrorCode::Conflict,
        message: message.to_owned(),
    })
}

/// For anything that needs an account, when the player is not signed in.
pub fn signed_out() -> Error {
    Error::Expected(ApiError {
        code: ErrorCode::SignedOut,
        message: "Sign in to continue.".to_owned(),
    })
}

/// For a change that another website may have asked for.
pub fn forbidden() -> Error {
    Error::Expected(ApiError {
        code: ErrorCode::Forbidden,
        message: "This can only be done from Mimir itself.".to_owned(),
    })
}

/// For taking part in a campaign that the player only looks at.
pub fn not_joined() -> Error {
    Error::Expected(ApiError {
        code: ErrorCode::Forbidden,
        message: "Join the campaign first to take part in it.".to_owned(),
    })
}

impl From<worker::Error> for Error {
    fn from(error: worker::Error) -> Self {
        Self::Fault(error)
    }
}

impl Error {
    /// Writes a fault to the server's log.
    pub fn log(&self) {
        if let Self::Fault(error) = self {
            console_error!("{error}");
        }
    }

    pub fn into_response(self) -> worker::Result<Response> {
        self.log();
        let body = match self {
            Self::Expected(body) => body,
            Self::Fault(_) => ApiError {
                code: ErrorCode::Internal,
                message: "Something went wrong on the server. Try again.".to_owned(),
            },
        };
        Ok(Response::from_json(&body)?.with_status(body.code.status()))
    }
}

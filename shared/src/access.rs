use serde::{Deserialize, Serialize};

/// A browser that is signed in. The browser has the token, and the database only its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub token_hash: String,
    pub user_id: String,
    pub created_at: i64,
    pub expires_at: i64,
}

/// An invite code, which admits one new account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub id: String,
    pub code_hash: String,
    /// The first letters of the code, so that players can tell codes apart.
    pub hint: String,
    pub created_by_id: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub used_by_id: Option<String>,
    pub used_at: Option<i64>,
}

/// A try at an invite code by someone without an account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteGuess {
    pub discord_id: String,
    pub guessed_at: i64,
}

/// An invite code that still works, as players see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenInvite {
    pub id: String,
    pub hint: String,
    /// The name of a player.
    pub created_by: String,
    pub expires_at: i64,
}

/// An invite code that was just created. Only this answer contains the code itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewInvite {
    pub code: String,
    pub expires_at: i64,
}

/// Why signing in did not work. The API adds its code to the address of the sign-in screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignInProblem {
    /// The player said no on Discord's page.
    Cancelled,
    /// It took too long, or it was not started in this browser.
    Expired,
    /// There is no account yet, and no invite code was given.
    InviteNeeded,
    /// The invite code is wrong, used or expired.
    InviteRefused,
    /// Too many codes in a short time.
    TooManyGuesses,
    /// A fault in the server or in Discord. Its cause is only in the server's log.
    Failed,
}

impl SignInProblem {
    const ALL: [Self; 6] = [
        Self::Cancelled,
        Self::Expired,
        Self::InviteNeeded,
        Self::InviteRefused,
        Self::TooManyGuesses,
        Self::Failed,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::InviteNeeded => "invite_needed",
            Self::InviteRefused => "invite_refused",
            Self::TooManyGuesses => "too_many_guesses",
            Self::Failed => "failed",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|problem| problem.code() == code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_stands_for_one_problem() {
        for problem in SignInProblem::ALL {
            assert_eq!(SignInProblem::from_code(problem.code()), Some(problem));
        }
        assert_eq!(SignInProblem::from_code("something else"), None);
    }
}

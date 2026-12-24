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
    pub code_hash: String,
    pub created_by_id: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub used_by_id: Option<String>,
    pub used_at: Option<i64>,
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
    /// A fault in the server or in Discord. Its cause is only in the server's log.
    Failed,
}

impl SignInProblem {
    const ALL: [Self; 5] = [
        Self::Cancelled,
        Self::Expired,
        Self::InviteNeeded,
        Self::InviteRefused,
        Self::Failed,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::InviteNeeded => "invite_needed",
            Self::InviteRefused => "invite_refused",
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

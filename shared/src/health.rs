use serde::{Deserialize, Serialize};

/// The answer of `GET /api/health` while everything works. Otherwise it is an [`ApiError`].
///
/// [`ApiError`]: crate::ApiError
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub ok: bool,
}

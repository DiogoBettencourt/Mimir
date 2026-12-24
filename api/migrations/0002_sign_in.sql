-- Sessions, and the invite codes that admit new accounts.
--
-- Only hashes of the secrets are stored, so nobody can sign in with what a backup contains.

CREATE TABLE sessions (
    token_hash TEXT NOT NULL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users (id),
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
) STRICT;

CREATE INDEX sessions_by_expiry ON sessions (expires_at);

-- Each code admits one account.
CREATE TABLE invites (
    code_hash TEXT NOT NULL PRIMARY KEY,
    created_by_id TEXT NOT NULL REFERENCES users (id),
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    used_by_id TEXT REFERENCES users (id),
    used_at INTEGER,
    CHECK ((used_by_id IS NULL) = (used_at IS NULL))
) STRICT;

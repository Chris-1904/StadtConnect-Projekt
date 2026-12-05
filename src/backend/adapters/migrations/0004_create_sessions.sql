CREATE TABLE sessions (
    id                 uuid PRIMARY KEY,
    user_id            uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    restore_token_hash bytea NOT NULL UNIQUE CHECK (octet_length(restore_token_hash) = 32),
    created_at         timestamptz NOT NULL CHECK (isfinite(created_at)),
    expires_at         timestamptz NOT NULL CHECK (
        isfinite(expires_at) AND expires_at = created_at + interval '24 hours'
    )
);

CREATE INDEX sessions_user_expires_at ON sessions (user_id, expires_at);
CREATE INDEX sessions_expires_at ON sessions (expires_at);

CREATE TABLE session_access_tokens (
    token_hash bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    session_id uuid NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    issued_at  timestamptz NOT NULL CHECK (isfinite(issued_at)),
    expires_at timestamptz NOT NULL CHECK (
        isfinite(expires_at) AND expires_at > issued_at AND expires_at <= issued_at + interval '10 minutes'
    )
);

CREATE INDEX session_access_tokens_session_expires_at ON session_access_tokens (session_id, expires_at);
CREATE INDEX session_access_tokens_expires_at ON session_access_tokens (expires_at);

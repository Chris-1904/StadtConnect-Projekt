CREATE TABLE rate_limit_buckets (
    scope             text COLLATE "C" NOT NULL CHECK (
        scope IN ('register-global', 'register-client', 'register-email')
    ),
    key_digest        bytea NOT NULL CHECK (octet_length(key_digest) = 32),
    window_started_at timestamptz NOT NULL CHECK (isfinite(window_started_at)),
    expires_at        timestamptz NOT NULL CHECK (
        isfinite(expires_at) AND expires_at > window_started_at
    ),
    used              integer NOT NULL CHECK (used > 0),
    PRIMARY KEY (scope, key_digest, window_started_at)
);

CREATE INDEX rate_limit_buckets_expires_at ON rate_limit_buckets (expires_at);

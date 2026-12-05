CREATE TABLE users (
    id               uuid PRIMARY KEY,
    display_name     text NOT NULL CHECK (
        char_length(display_name) BETWEEN 1 AND 80
        AND display_name = btrim(display_name)
    ),
    email_normalized text COLLATE "C" NOT NULL CHECK (
        octet_length(email_normalized) BETWEEN 3 AND 254
        AND email_normalized = lower(email_normalized)
        AND email_normalized = btrim(email_normalized)
    ),
    birth_date       date NOT NULL CHECK (isfinite(birth_date)),
    password_hash    text NOT NULL CHECK (btrim(password_hash) <> ''),
    created_at       timestamptz NOT NULL CHECK (isfinite(created_at)),
    CONSTRAINT users_email_normalized_key UNIQUE (email_normalized)
);

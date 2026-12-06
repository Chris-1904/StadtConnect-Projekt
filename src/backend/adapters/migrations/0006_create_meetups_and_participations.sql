CREATE TABLE meetups (
    id uuid PRIMARY KEY,
    host_id uuid NOT NULL REFERENCES users (id) ON DELETE RESTRICT,
    place_id text NOT NULL REFERENCES places (id) ON DELETE RESTRICT
        CHECK (char_length(place_id) BETWEEN 1 AND 128),
    kind text NOT NULL CHECK (kind IN ('sport', 'study')),
    category text NOT NULL,
    title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 90 AND btrim(title) = title),
    description text CHECK (char_length(description) BETWEEN 1 AND 800 AND btrim(description) = description),
    starts_at timestamptz NOT NULL CHECK (
        starts_at >= TIMESTAMPTZ '0001-01-01 00:00:00+00'
        AND starts_at < TIMESTAMPTZ '10000-01-01 00:00:00+00'
    ),
    ends_at timestamptz CHECK (ends_at > starts_at AND ends_at < TIMESTAMPTZ '10000-01-01 00:00:00+00'),
    meeting_point text NOT NULL CHECK (
        char_length(meeting_point) BETWEEN 1 AND 180 AND btrim(meeting_point) = meeting_point
    ),
    max_participants smallint NOT NULL CHECK (max_participants BETWEEN 2 AND 50),
    level text,
    topic text,
    created_at timestamptz NOT NULL CHECK (isfinite(created_at) AND starts_at > created_at),
    CONSTRAINT meetups_kind_fields_check CHECK (
        (kind = 'sport' AND category IN (
            'BMX-Anlagen', 'Basketballplätze', 'Calisthenics-Anlagen',
            'Fußballplätze / Bolzplätze', 'Laufbahnen', 'Skateparks', 'Tischtennisplatten'
        ) AND level IS NOT NULL AND level IN ('all', 'beginner', 'advanced') AND topic IS NULL)
        OR (kind = 'study' AND category = 'Bibliotheken' AND level IS NULL AND topic IS NOT NULL
            AND char_length(topic) BETWEEN 1 AND 100 AND btrim(topic) = topic)
    )
);

CREATE INDEX meetups_starts_at_id_idx ON meetups (starts_at, id);
CREATE INDEX meetups_place_id_idx ON meetups (place_id);
CREATE INDEX meetups_host_id_idx ON meetups (host_id);

CREATE TABLE participations (
    meetup_id uuid NOT NULL REFERENCES meetups (id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE RESTRICT,
    joined_at timestamptz NOT NULL CHECK (isfinite(joined_at)),
    PRIMARY KEY (meetup_id, user_id)
);

CREATE INDEX participations_user_id_meetup_id_idx ON participations (user_id, meetup_id);

ALTER TABLE meetups ADD CONSTRAINT meetups_host_participation_fk
    FOREIGN KEY (id, host_id) REFERENCES participations (meetup_id, user_id)
    ON DELETE NO ACTION DEFERRABLE INITIALLY DEFERRED;

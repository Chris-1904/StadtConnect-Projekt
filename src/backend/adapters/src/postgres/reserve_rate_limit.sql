WITH period AS (
    SELECT date_bin(make_interval(secs => $3), coalesce($5::timestamptz, statement_timestamp()), TIMESTAMPTZ '2000-01-01 00:00:00+00') AS starts,
           make_interval(secs => $3) AS width
), reservation AS (
    INSERT INTO rate_limit_buckets (scope, key_digest, window_started_at, expires_at, used)
    SELECT $1, $2, starts, starts + width, 1 FROM period
    ON CONFLICT (scope, key_digest, window_started_at) DO UPDATE
    SET used = rate_limit_buckets.used + 1
    WHERE rate_limit_buckets.used < $4
    RETURNING 1
)
SELECT CASE WHEN EXISTS (SELECT FROM reservation) THEN 0
            ELSE GREATEST(1, ceil(extract(epoch FROM starts + width - coalesce($5::timestamptz, clock_timestamp())))::bigint)
       END FROM period

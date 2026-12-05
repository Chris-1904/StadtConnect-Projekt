ALTER TABLE rate_limit_buckets DROP CONSTRAINT rate_limit_buckets_scope_check;

ALTER TABLE rate_limit_buckets ADD CONSTRAINT rate_limit_buckets_scope_check CHECK (
    scope IN (
        'register-global', 'register-client', 'register-email',
        'login-global', 'login-client', 'login-email',
        'restore-global', 'restore-client', 'restore-session',
        'meetup-read-global', 'meetup-read-client', 'meetup-write-account'
    )
);

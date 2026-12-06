SELECT current_user = 'stadtconnect_app'
    AND session_user = current_user
    AND EXISTS (
        SELECT FROM pg_roles
        WHERE rolname = current_user AND rolcanlogin AND NOT rolsuper AND NOT rolcreatedb
        AND NOT rolcreaterole AND NOT rolreplication AND NOT rolbypassrls AND NOT rolinherit
    )
    AND NOT EXISTS (SELECT FROM pg_auth_members WHERE member = current_user::regrole)
    AND NOT has_database_privilege(current_database(), 'CREATE, TEMP')
    AND has_schema_privilege('public', 'USAGE')
    AND NOT has_schema_privilege('public', 'CREATE')
    AND has_table_privilege('public.places', 'SELECT')
    AND NOT has_table_privilege('public.places', 'INSERT, UPDATE, DELETE, TRUNCATE')
    AND NOT has_table_privilege('public._sqlx_migrations', 'SELECT, INSERT, UPDATE, DELETE, TRUNCATE')
    AND has_table_privilege('public.users', 'INSERT')
    AND NOT has_table_privilege('public.users', 'SELECT, UPDATE, DELETE, TRUNCATE')
    AND has_column_privilege('public.users', 'id', 'SELECT')
    AND has_column_privilege('public.users', 'email_normalized', 'SELECT')
    AND has_column_privilege('public.users', 'display_name', 'SELECT')
    AND has_column_privilege('public.users', 'password_hash', 'SELECT')
    AND has_column_privilege('public.users', 'password_hash', 'UPDATE')
    AND NOT has_column_privilege('public.users', 'birth_date', 'SELECT')
    AND NOT has_column_privilege('public.users', 'created_at', 'SELECT')
    AND NOT has_column_privilege('public.users', 'email_normalized', 'UPDATE')
    AND has_table_privilege('public.sessions', 'SELECT')
    AND has_table_privilege('public.sessions', 'INSERT')
    AND has_table_privilege('public.sessions', 'DELETE')
    AND has_column_privilege('public.sessions', 'expires_at', 'UPDATE')
    AND NOT has_table_privilege('public.sessions', 'TRUNCATE, UPDATE')
    AND NOT has_column_privilege('public.sessions', 'created_at', 'UPDATE')
    AND has_table_privilege('public.session_access_tokens', 'SELECT')
    AND has_table_privilege('public.session_access_tokens', 'INSERT')
    AND has_table_privilege('public.session_access_tokens', 'DELETE')
    AND NOT has_any_column_privilege('public.session_access_tokens', 'UPDATE')
    AND NOT has_table_privilege('public.session_access_tokens', 'TRUNCATE')
    AND has_table_privilege('public.rate_limit_buckets', 'SELECT')
    AND has_table_privilege('public.rate_limit_buckets', 'INSERT')
    AND has_table_privilege('public.rate_limit_buckets', 'DELETE')
    AND has_column_privilege('public.rate_limit_buckets', 'used', 'UPDATE')
    AND NOT has_table_privilege('public.rate_limit_buckets', 'UPDATE, TRUNCATE')
    AND EXISTS (
        SELECT FROM pg_constraint
        WHERE conrelid = 'public.users'::regclass
        AND conname = 'users_email_normalized_key' AND contype = 'u'
    )
    AND (SELECT count(*) FROM (SELECT id, host_id, place_id, kind, category, title, description,
        starts_at, ends_at, meeting_point, max_participants, level, topic FROM public.meetups LIMIT 0) m) = 0
    AND (SELECT count(*) FROM (SELECT meetup_id, user_id, joined_at FROM public.participations LIMIT 0) p) = 0
    AND NOT has_table_privilege('public.meetups', 'INSERT')
    AND NOT has_table_privilege('public.participations', 'INSERT')
    AND NOT has_table_privilege('public.meetups', 'UPDATE')
    AND has_column_privilege('public.meetups', 'id', 'UPDATE')
    AND NOT EXISTS (
        SELECT FROM pg_attribute
        WHERE attrelid = 'public.meetups'::regclass
            AND attnum > 0 AND NOT attisdropped AND attname <> 'id'
            AND has_column_privilege(attrelid, attnum, 'UPDATE')
    )
    AND NOT has_any_column_privilege('public.participations', 'UPDATE')
    AND (SELECT bool_and(has_column_privilege('public.meetups', column_name, 'INSERT'))
        FROM unnest(ARRAY['id', 'host_id', 'place_id', 'kind', 'category', 'title', 'description',
            'starts_at', 'ends_at', 'meeting_point', 'max_participants', 'level', 'topic', 'created_at']) AS columns(column_name))
    AND (SELECT bool_and(has_column_privilege('public.participations', column_name, 'INSERT'))
        FROM unnest(ARRAY['meetup_id', 'user_id', 'joined_at']) AS columns(column_name))
    AND NOT has_table_privilege('public.meetups', 'DELETE, TRUNCATE')
    AND has_table_privilege('public.participations', 'DELETE')
    AND NOT has_table_privilege('public.participations', 'TRUNCATE')
    AND NOT has_column_privilege('public.meetups', 'created_at', 'SELECT')
    AND (SELECT count(*) FROM public.places) = 25

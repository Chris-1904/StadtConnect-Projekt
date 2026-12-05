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
    AND (SELECT count(*) FROM public.places) = 25

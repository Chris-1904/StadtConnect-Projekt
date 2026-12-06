DO $provision$
BEGIN
    IF current_user IN ('stadtconnect_owner', 'stadtconnect_migrator', 'stadtconnect_app')
        OR NOT EXISTS (SELECT FROM pg_roles WHERE rolname = current_user AND rolsuper)
        OR NOT EXISTS (
            SELECT FROM pg_database
            WHERE datname = current_database() AND datdba = current_user::regrole
        )
        OR current_database() IN ('postgres', 'template0', 'template1') THEN
        RAISE EXCEPTION 'StadtConnect requires the bootstrap owner of a dedicated database';
    END IF;

    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'stadtconnect_owner') THEN
        CREATE ROLE stadtconnect_owner;
    END IF;
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'stadtconnect_migrator') THEN
        CREATE ROLE stadtconnect_migrator;
    END IF;
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'stadtconnect_app') THEN
        CREATE ROLE stadtconnect_app;
    END IF;

    ALTER ROLE stadtconnect_owner NOLOGIN NOSUPERUSER NOINHERIT NOCREATEDB NOCREATEROLE
        NOREPLICATION NOBYPASSRLS PASSWORD NULL;
    ALTER ROLE stadtconnect_migrator LOGIN NOSUPERUSER NOINHERIT NOCREATEDB NOCREATEROLE
        NOREPLICATION NOBYPASSRLS;
    ALTER ROLE stadtconnect_app LOGIN NOSUPERUSER NOINHERIT NOCREATEDB NOCREATEROLE
        NOREPLICATION NOBYPASSRLS;
    GRANT stadtconnect_owner TO stadtconnect_migrator WITH INHERIT FALSE, SET TRUE, ADMIN FALSE;

    -- Unerwartete Mitgliedschaften werden vor der Freigabe als Konfigurationsfehler behandelt.
    IF EXISTS (
        SELECT FROM pg_auth_members
        WHERE member IN ('stadtconnect_owner'::regrole, 'stadtconnect_migrator'::regrole, 'stadtconnect_app'::regrole)
        AND NOT (member = 'stadtconnect_migrator'::regrole AND roleid = 'stadtconnect_owner'::regrole
                 AND set_option AND NOT inherit_option AND NOT admin_option)
    ) THEN
        RAISE EXCEPTION 'Unexpected StadtConnect role membership';
    END IF;

    EXECUTE format('ALTER ROLE stadtconnect_migrator PASSWORD %L',
        current_setting('stadtconnect.migrator_password'));
    EXECUTE format('ALTER ROLE stadtconnect_app PASSWORD %L',
        current_setting('stadtconnect.app_password'));

    EXECUTE format('REVOKE ALL ON DATABASE %I FROM PUBLIC, stadtconnect_app, stadtconnect_migrator, stadtconnect_owner',
        current_database());
    EXECUTE format('GRANT CONNECT ON DATABASE %I TO stadtconnect_app, stadtconnect_migrator',
        current_database());
    EXECUTE format('ALTER ROLE stadtconnect_app IN DATABASE %I SET search_path = public, pg_temp',
        current_database());
    EXECUTE format('ALTER ROLE stadtconnect_migrator IN DATABASE %I SET search_path = public, pg_temp',
        current_database());

    ALTER SCHEMA public OWNER TO stadtconnect_owner;
    REVOKE ALL ON SCHEMA public FROM PUBLIC, stadtconnect_migrator;
    REVOKE CREATE ON SCHEMA public FROM stadtconnect_app;
    ALTER TABLE IF EXISTS public.places OWNER TO stadtconnect_owner;
    ALTER TABLE IF EXISTS public._sqlx_migrations OWNER TO stadtconnect_owner;
END
$provision$;

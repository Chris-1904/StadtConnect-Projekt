REVOKE ALL ON TABLE public.places, public.users, public.rate_limit_buckets, public.sessions,
    public.session_access_tokens, public._sqlx_migrations
    FROM PUBLIC, stadtconnect_app, stadtconnect_migrator;
GRANT USAGE ON SCHEMA public TO stadtconnect_app;
GRANT SELECT ON TABLE public.places TO stadtconnect_app;
GRANT INSERT ON TABLE public.users TO stadtconnect_app;
GRANT SELECT, INSERT, DELETE ON TABLE public.rate_limit_buckets TO stadtconnect_app;
GRANT UPDATE (used) ON TABLE public.rate_limit_buckets TO stadtconnect_app;
GRANT SELECT (id, display_name, email_normalized, password_hash) ON TABLE public.users TO stadtconnect_app;
GRANT UPDATE (password_hash) ON TABLE public.users TO stadtconnect_app;
GRANT SELECT, INSERT, DELETE ON TABLE public.sessions, public.session_access_tokens TO stadtconnect_app;
GRANT UPDATE (expires_at) ON TABLE public.sessions TO stadtconnect_app;
REVOKE ALL ON TABLE public.meetups, public.participations FROM PUBLIC, stadtconnect_app, stadtconnect_migrator;
GRANT SELECT (id, host_id, place_id, kind, category, title, description, starts_at, ends_at,
    meeting_point, max_participants, level, topic) ON TABLE public.meetups TO stadtconnect_app;
GRANT SELECT (meetup_id, user_id, joined_at) ON TABLE public.participations TO stadtconnect_app;
GRANT INSERT (id, host_id, place_id, kind, category, title, description, starts_at, ends_at,
    meeting_point, max_participants, level, topic, created_at) ON TABLE public.meetups TO stadtconnect_app;
GRANT INSERT (meetup_id, user_id, joined_at) ON TABLE public.participations TO stadtconnect_app;
-- PostgreSQL verlangt für SELECT FOR UPDATE ein UPDATE-Recht auf mindestens einer Spalte.
GRANT UPDATE (id) ON TABLE public.meetups TO stadtconnect_app;
GRANT DELETE ON TABLE public.participations TO stadtconnect_app;

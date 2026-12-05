REVOKE ALL ON TABLE public.places, public.users, public.rate_limit_buckets, public._sqlx_migrations
    FROM PUBLIC, stadtconnect_app, stadtconnect_migrator;
GRANT USAGE ON SCHEMA public TO stadtconnect_app;
GRANT SELECT ON TABLE public.places TO stadtconnect_app;
GRANT INSERT ON TABLE public.users TO stadtconnect_app;
GRANT SELECT, INSERT, DELETE ON TABLE public.rate_limit_buckets TO stadtconnect_app;
GRANT UPDATE (used) ON TABLE public.rate_limit_buckets TO stadtconnect_app;

mod config;

use std::{env, io, process::ExitCode, sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use zeroize::Zeroizing;

use stadtconnect_adapters::{
    crypto::{Argon2id, OpaqueTokens},
    http,
    postgres::{
        self, PostgresAccounts, PostgresMeetupWriter, PostgresMeetups, PostgresParticipations,
        PostgresPlaces, PostgresRateLimiter, PostgresSessions,
    },
};
use stadtconnect_core::{
    application::{
        ListCatalogPlaces,
        accounts::RegisterUniversityAccount,
        meetups::{CreateMeetups, PublicMeetups},
        participations::Participations,
        sessions::AccountSessions,
    },
    ports::time::Clock,
};
use tokio::net::TcpListener;
use tracing::{Level, error, info};
use tracing_subscriber::{filter::Targets, fmt::writer::MakeWriterExt, layer::SubscriberExt};

use config::{AuthConfig, Config, invalid, required_env};

#[tokio::main]
async fn main() -> ExitCode {
    let targets = Targets::new()
        .with_target(module_path!(), Level::INFO)
        .with_target(http::REQUEST_LOG_TARGET, Level::INFO);
    let writer = io::stderr.with_max_level(Level::ERROR).or_else(io::stdout);
    let logs = tracing_subscriber::fmt::layer()
        .json()
        .with_ansi(false)
        .with_writer(writer);
    tracing::subscriber::set_global_default(
        tracing_subscriber::registry().with(logs).with(targets),
    )
    .expect("JSON-Logging einmalig initialisieren");

    match run_mode().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(error = %error, "StadtConnect-Server beendet");
            ExitCode::FAILURE
        }
    }
}

async fn run_mode() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let mode = args.next();
    if args.next().is_some() {
        return Err(invalid(
            "Erwarteter Startmodus: serve, provision oder migrate",
        ));
    }
    match mode.as_deref().and_then(std::ffi::OsStr::to_str) {
        None if mode.is_none() => serve().await,
        Some("serve") => serve().await,
        Some("--version") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("provision") => {
            let url = required_env("DATABASE_URL")?;
            let migrator = Zeroizing::new(required_env("STADTCONNECT_MIGRATOR_PASSWORD")?);
            let app = Zeroizing::new(required_env("STADTCONNECT_APP_PASSWORD")?);
            let bootstrap = env::var("PGPASSWORD").ok().map(Zeroizing::new);
            if migrator == app
                || bootstrap
                    .as_ref()
                    .is_some_and(|value| value == &migrator || value == &app)
            {
                return Err(invalid("PostgreSQL-Rollen benötigen getrennte Passwörter"));
            }
            postgres::provision(&url, &migrator, &app)
                .await
                .map_err(io::Error::other)?;
            info!("PostgreSQL-Rollen eingerichtet");
            Ok(())
        }
        Some("migrate") => {
            let url = required_env("DATABASE_URL")?;
            let inserted = postgres::migrate(&url).await.map_err(io::Error::other)?;
            info!(
                inserted_places = inserted,
                "PostgreSQL-Migrationen und Ortsimport abgeschlossen"
            );
            Ok(())
        }
        _ => Err(invalid(
            "Erwarteter Startmodus: serve, provision oder migrate",
        )),
    }
}

struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

async fn serve() -> io::Result<()> {
    let config = Config::from_env()?;
    let auth = AuthConfig::from_env(config.listen_address)?;
    let pool = postgres::connect_app(&config.database_url)
        .await
        .map_err(io::Error::other)?;
    if !postgres::is_ready(&pool).await {
        return Err(io::Error::other(
            "PostgreSQL-Schema oder Anwendungsrechte sind nicht bereit",
        ));
    }

    let address = config.listen_address;
    let listener = TcpListener::bind(address).await.map_err(|error| {
        io::Error::new(error.kind(), "HTTP-Listener konnte nicht gebunden werden")
    })?;

    let places = ListCatalogPlaces::new(PostgresPlaces::new(pool.clone()));
    let crypto = Argon2id::new();
    let limiter = PostgresRateLimiter::new(pool.clone(), auth.rate_key, auth.limits)
        .with_session_limits(auth.session_limits);
    let register = RegisterUniversityAccount::new(
        PostgresAccounts::new(pool.clone()),
        crypto.clone(),
        limiter.clone(),
        SystemClock,
        auth.domains.clone(),
    );
    let session_store = PostgresSessions::new(pool.clone(), limiter.clone());
    let sessions = Arc::new(AccountSessions::new(
        PostgresAccounts::new(pool.clone()),
        session_store.clone(),
        crypto,
        OpaqueTokens,
        limiter.clone(),
        auth.domains,
    ));
    let cleanup_pool = pool.clone();
    tokio::spawn(async move {
        let mut schedule = tokio::time::interval(Duration::from_secs(60));
        schedule.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            schedule.tick().await;
            if postgres::clean_expired(&cleanup_pool).await.is_err() {
                error!("Abgelaufene Quoten konnten nicht bereinigt werden");
            }
            if postgres::clean_expired_sessions(&cleanup_pool)
                .await
                .is_err()
            {
                error!("Abgelaufene Sitzungsdaten konnten nicht bereinigt werden");
            }
        }
    });
    let meetups = PublicMeetups::new(PostgresMeetups::new(pool.clone()), SystemClock);
    let creation = CreateMeetups::new(PostgresMeetupWriter::new(
        pool.clone(),
        session_store.clone(),
    ));
    let participations =
        Participations::new(PostgresParticipations::new(pool.clone(), session_store));
    let app = http::routes_with_auth(
        places,
        move || {
            let pool = pool.clone();
            async move { postgres::is_ready(&pool).await }
        },
        register,
        sessions.clone(),
        auth.http.clone(),
        auth.cookies,
        auth.host,
    );

    let app = http::with_meetup_creation(app, creation, sessions.clone(), limiter.clone());
    let app = http::with_participations(app, participations, sessions, limiter.clone());
    let app = http::with_public_meetups(app, meetups, limiter, auth.http);

    info!(%address, "StadtConnect-Server lauscht");
    http::serve(listener, app)
        .await
        .map_err(|error| io::Error::new(error.kind(), "HTTP-Server fehlgeschlagen"))
}

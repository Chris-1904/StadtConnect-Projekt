mod config;

use std::{io, process::ExitCode};

use stadtconnect_adapters::{
    http,
    postgres::{self, PostgresPlaces},
};
use stadtconnect_core::application::ListCatalogPlaces;
use tokio::net::TcpListener;
use tracing::{Level, error, info};
use tracing_subscriber::{filter::Targets, fmt::writer::MakeWriterExt, layer::SubscriberExt};

use config::Config;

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

    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(error = %error, "StadtConnect-Server beendet");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> io::Result<()> {
    let config = Config::from_env()?;
    let pool = postgres::connect(&config.database_url)
        .await
        .map_err(io::Error::other)?;
    let inserted = postgres::initialize(&pool)
        .await
        .map_err(io::Error::other)?;
    info!(inserted_places = inserted, "Ortsmigrationen abgeschlossen");

    let address = config.listen_address;
    let listener = TcpListener::bind(address).await.map_err(|error| {
        io::Error::new(error.kind(), "HTTP-Listener konnte nicht gebunden werden")
    })?;

    info!(%address, "StadtConnect-Server lauscht");
    let places = ListCatalogPlaces::new(PostgresPlaces::new(pool.clone()));
    let app = http::router(places, move || {
        let pool = pool.clone();
        async move { postgres::is_ready(&pool).await }
    });
    http::serve(listener, app)
        .await
        .map_err(|error| io::Error::new(error.kind(), "HTTP-Server fehlgeschlagen"))
}

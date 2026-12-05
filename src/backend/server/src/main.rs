mod config;

use std::{io, process::ExitCode};

use stadtconnect_adapters::{
    http,
    postgres::{self, PostgresPlaces},
};
use stadtconnect_core::application::ListCatalogPlaces;
use tokio::net::TcpListener;

use config::Config;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("StadtConnect-Server: {error}");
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
    println!("Ortsmigrationen abgeschlossen, {inserted} Orte neu importiert");

    let address = config.listen_address;
    let listener = TcpListener::bind(address).await.map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("HTTP-Bindung an {address} fehlgeschlagen: {error}"),
        )
    })?;

    println!("StadtConnect-Server lauscht auf http://{address}");
    let places = ListCatalogPlaces::new(PostgresPlaces::new(pool.clone()));
    let app = http::router(places, move || {
        let pool = pool.clone();
        async move { postgres::is_ready(&pool).await }
    });
    http::serve(listener, app).await
}

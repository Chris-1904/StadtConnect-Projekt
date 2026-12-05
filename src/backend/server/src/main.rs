mod config;

use std::{io, process::ExitCode};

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
    let address = Config::from_env()?.listen_address;
    let listener = TcpListener::bind(address).await.map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("HTTP-Bindung an {address} fehlgeschlagen: {error}"),
        )
    })?;

    println!("StadtConnect-Server lauscht auf http://{address}");
    stadtconnect_adapters::http::serve(listener).await
}

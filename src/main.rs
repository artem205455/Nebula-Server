use nebula_server::{api, config::Config};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let config = match Config::from_env() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("nebula-server: {error}");
            std::process::exit(2);
        }
    };
    let listen = std::env::var("LISTEN").unwrap_or_else(|_| "0.0.0.0:39079".to_string());
    let address: SocketAddr = match listen.parse() {
        Ok(address) => address,
        Err(error) => {
            eprintln!("nebula-server: LISTEN is not an address ({listen}): {error}");
            std::process::exit(2);
        }
    };
    let listener = match tokio::net::TcpListener::bind(address).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("nebula-server: cannot listen on {address}: {error}");
            std::process::exit(1);
        }
    };
    eprintln!(
        "nebula-server {} listening on {address}, public base {}",
        env!("CARGO_PKG_VERSION"),
        config.public_base_url
    );
    let app = api::router(api::AppState::new(config));
    if let Err(error) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        eprintln!("nebula-server: {error}");
        std::process::exit(1);
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

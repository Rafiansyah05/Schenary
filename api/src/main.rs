use std::time::Duration;

use schenary_api::{config::Config, routes, state::AppState, worker};
use tracing_subscriber::EnvFilter;

const CLOSE_WITHIN: Duration = Duration::from_secs(5);

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[tokio::main]
async fn main() -> Result<(), BoxError> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env()?;
    let bind_addr = config.bind_addr.clone();
    let state = AppState::new(config)?;
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!(%bind_addr, "server siap");
    tokio::spawn(worker::run(state.clone()));
    let server =
        axum::serve(listener, routes::router(state)?).with_graceful_shutdown(shutdown_signal());
    tokio::select! {
        result = server => result?,
        () = close_open_streams() => {}
    }
    Ok(())
}

async fn close_open_streams() {
    shutdown_signal().await;
    tokio::time::sleep(CLOSE_WITHIN).await;
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}

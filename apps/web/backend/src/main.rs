//! Starts the web backend: connects to PostgreSQL, applies the migrations and
//! serves the API on [`BackendConfig::port`].

use soteria_web_backend::{app_state::AppState, config::BackendConfig, routes::ApiRouter};
use sqlx::PgPool;
use tokio::net::TcpListener;

/// # Errors
///
/// Fails when a setting is missing or invalid (see [`BackendConfig::from_env`]), the database can't be
/// reached or migrated, or the port can't be listened on.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
  dotenvy::dotenv().ok();
  tracing_subscriber::fmt::init();

  let config = BackendConfig::from_env()?;
  let pool = PgPool::connect(&config.database_url).await?;
  sqlx::migrate!().run(&pool).await?;

  let state = AppState {
    pool,
    desktop_api_key: config.desktop_api_key,
    is_cookie_secure: config.is_cookie_secure,
  };
  let listener = TcpListener::bind(("0.0.0.0", config.port)).await?;
  tracing::info!("listening on port {}", config.port);

  axum::serve(listener, ApiRouter::build(state)).await?;
  Ok(())
}

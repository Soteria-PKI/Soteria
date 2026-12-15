use std::env::{self, VarError};

/// The port used when `BACKEND_PORT` isn't set. The web frontend's dev server
/// forwards `/api` to it.
pub const DEFAULT_PORT: u16 = 3000;

/// The backend's settings, read from environment variables by
/// [`BackendConfig::from_env`].
#[derive(Debug, Clone)]
pub struct BackendConfig {
  /// `POSTGRES_URL`, the database to connect to.
  pub database_url: String,
  /// `DESKTOP_API_KEY`, the key the desktop app must send in `X-Api-Key`.
  pub desktop_api_key: String,
  /// `BACKEND_PORT`, or [`DEFAULT_PORT`].
  pub port: u16,
  /// `SESSION_COOKIE_SECURE`: whether the session cookie is only sent over
  /// HTTPS. Defaults to `true`; set it to `false` for local development.
  pub is_cookie_secure: bool,
}

impl BackendConfig {
  /// Reads every setting.
  ///
  /// # Errors
  ///
  /// Fails when `POSTGRES_URL` or `DESKTOP_API_KEY` is missing, or when
  /// `BACKEND_PORT` or `SESSION_COOKIE_SECURE` can't be parsed.
  pub fn from_env() -> Result<Self, String> {
    let desktop_api_key = Self::required("DESKTOP_API_KEY")?;
    if desktop_api_key.trim().is_empty() {
      return Err("DESKTOP_API_KEY must not be empty".to_string());
    }

    let port = match env::var("BACKEND_PORT") {
      Ok(port) => port
        .parse()
        .map_err(|_| format!("BACKEND_PORT is not a valid port: {port}"))?,
      Err(_) => DEFAULT_PORT,
    };
    let is_cookie_secure = match env::var("SESSION_COOKIE_SECURE") {
      Ok(value) => value
        .parse()
        .map_err(|_| format!("SESSION_COOKIE_SECURE must be true or false: {value}"))?,
      Err(_) => true,
    };

    Ok(Self {
      database_url: Self::database_url()?,
      desktop_api_key,
      port,
      is_cookie_secure,
    })
  }

  /// Reads only `POSTGRES_URL`, for tools such as the `create_admin` binary.
  ///
  /// # Errors
  ///
  /// Fails when `POSTGRES_URL` is missing.
  pub fn database_url() -> Result<String, String> {
    Self::required("POSTGRES_URL")
  }

  /// Reads the environment variable called `name`.
  ///
  /// # Errors
  ///
  /// Fails when it isn't set or isn't valid unicode.
  fn required(name: &str) -> Result<String, String> {
    env::var(name).map_err(|error| match error {
      VarError::NotPresent => format!("{name} must be set (see .env.example)"),
      VarError::NotUnicode(_) => format!("{name} is not valid unicode"),
    })
  }
}

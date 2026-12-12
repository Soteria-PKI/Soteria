use serde::Deserialize;
use ts_rs::TS;

/// What the web portal's login page sends to `POST /api/auth/login`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoginCredentials {
  pub username: String,
  pub password: String,
}

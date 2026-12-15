use sqlx::PgPool;

use crate::{
  appointments::AppointmentScheduler, auth::SessionStore, services::ServiceCatalogue,
  staff::StaffDirectory,
};

/// What every route handler shares, built once in `main.rs`.
#[derive(Debug, Clone)]
pub struct AppState {
  pub pool: PgPool,
  /// The key the desktop app must send in the `X-Api-Key` header, checked by
  /// [`DesktopClient`](crate::auth::DesktopClient).
  pub desktop_api_key: String,
  /// Whether the session cookie is only sent over HTTPS, see
  /// [`BackendConfig::is_cookie_secure`](crate::config::BackendConfig::is_cookie_secure).
  pub is_cookie_secure: bool,
}

impl AppState {
  pub fn scheduler(&self) -> AppointmentScheduler {
    AppointmentScheduler::new(self.pool.clone())
  }

  pub fn sessions(&self) -> SessionStore {
    SessionStore::new(self.pool.clone())
  }

  pub fn staff(&self) -> StaffDirectory {
    StaffDirectory::new(self.pool.clone())
  }

  pub fn services(&self) -> ServiceCatalogue {
    ServiceCatalogue::new(self.pool.clone())
  }
}

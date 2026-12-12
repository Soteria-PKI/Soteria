use serde::Deserialize;

use super::AppointmentStatus;

/// The query string of `GET /api/appointments`, such as `?status=pending`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AppointmentListQuery {
  /// Lists only the appointments with this status; all of them when left out.
  pub status: Option<AppointmentStatus>,
}

use serde::Serialize;
use ts_rs::TS;

/// A service customers can book, as listed by
/// [`ServiceCatalogue::list`](super::ServiceCatalogue::list).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Service {
  pub id: i64,
  pub name: String,
  /// `None` when the administrator didn't write one.
  pub description: Option<String>,
  /// How long an appointment for it lasts, used to find overlapping
  /// appointments.
  pub duration_minutes: i32,
  /// Whether it can still be requested from the desktop app.
  pub is_active: bool,
}

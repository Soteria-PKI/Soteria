use serde::Serialize;
use ts_rs::TS;

/// A service customers can book, as listed by
/// [`ServiceCatalogue::list`](super::ServiceCatalogue::list).
#[derive(Debug, Clone, PartialEq, Serialize, sqlx::FromRow, TS)]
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
  /// The final price of the version sent by the desktop app
  /// ([`ServiceCatalogue::save_from_desktop`](super::ServiceCatalogue::save_from_desktop)).
  /// `None` for a service made on the web.
  pub price: Option<f64>,
  /// `None` when the desktop app gave none, or for a service made on the web.
  pub category_name: Option<String>,
  /// The desktop app's number of the version sent. `None` for a service made
  /// on the web.
  pub version_number: Option<i32>,
}

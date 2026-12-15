use serde::Deserialize;
use ts_rs::TS;

/// What the desktop app sends for one of its services, at each publish,
/// archive or restore
/// ([`ServiceCatalogue::save_from_desktop`](super::ServiceCatalogue::save_from_desktop)).
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesktopService {
  pub name: String,
  /// An empty description counts as none.
  #[ts(optional)]
  pub description: Option<String>,
  #[ts(optional)]
  pub category_name: Option<String>,
  pub duration_minutes: i32,
  /// The final price of the version, in dollars.
  pub price: f64,
  pub desktop_version_id: i64,
  pub version_number: i32,
  /// `false` when the service is archived or has no published version: it is
  /// hidden from booking.
  pub published: bool,
}

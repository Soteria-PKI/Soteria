use serde::Deserialize;
use ts_rs::TS;

/// What an administrator sends to add a service
/// ([`ServiceCatalogue::create`](super::ServiceCatalogue::create)).
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewService {
  pub name: String,
  /// `None` when left out of the request: a service can do without one. An
  /// empty description counts as none.
  #[ts(optional)]
  pub description: Option<String>,
  pub duration_minutes: i32,
}

use serde::Deserialize;
use ts_rs::TS;

/// What an administrator sends to change a service
/// ([`ServiceCatalogue::update`](super::ServiceCatalogue::update)). Fields
/// left out stay as they are.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceUpdate {
  #[ts(optional)]
  pub name: Option<String>,
  /// An empty description removes it.
  #[ts(optional)]
  pub description: Option<String>,
  #[ts(optional)]
  pub duration_minutes: Option<i32>,
  #[ts(optional)]
  pub is_active: Option<bool>,
}

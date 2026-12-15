use serde::Deserialize;
use ts_rs::TS;

/// What an administrator sends to show or hide a service on the booking page
/// ([`ServiceCatalogue::set_availability`](super::ServiceCatalogue::set_availability)).
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceAvailability {
  pub is_active: bool,
}

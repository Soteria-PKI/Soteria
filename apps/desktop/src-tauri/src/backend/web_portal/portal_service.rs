use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A service that can be requested, as listed by
/// [`WebPortalClient::list_services`](super::WebPortalClient::list_services).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PortalService {
  pub id: i64,
  pub name: String,
  pub description: Option<String>,
  pub duration_minutes: i32,
  pub is_active: bool,
}

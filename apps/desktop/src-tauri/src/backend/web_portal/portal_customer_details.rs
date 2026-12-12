use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Who an appointment is for. The web portal recognizes a customer by their email.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PortalCustomerDetails {
  pub name: String,
  pub email: String,
  pub phone_number: Option<String>,
}

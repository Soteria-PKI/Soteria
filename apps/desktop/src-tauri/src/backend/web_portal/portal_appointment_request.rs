use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::PortalCustomerDetails;

/// What is sent to request an appointment
/// ([`WebPortalClient::request_appointment`](super::WebPortalClient::request_appointment)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PortalAppointmentRequest {
  pub service_id: i64,
  pub date_occurring: DateTime<Utc>,
  pub customer: PortalCustomerDetails,
}

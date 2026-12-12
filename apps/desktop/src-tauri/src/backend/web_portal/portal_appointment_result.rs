use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::PortalAppointmentStatus;

/// What the web portal says about a request: right after sending it
/// ([`WebPortalClient::request_appointment`](super::WebPortalClient::request_appointment)) and
/// when following up with its number
/// ([`WebPortalClient::appointment_status`](super::WebPortalClient::appointment_status)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PortalAppointmentResult {
  pub appointment_number: String,
  pub date_occurring: DateTime<Utc>,

  pub status: PortalAppointmentStatus,
  pub rejection_reason: Option<String>,
}

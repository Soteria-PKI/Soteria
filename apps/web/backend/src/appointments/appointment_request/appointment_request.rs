use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::customers::CustomerDetails;

/// What the desktop app, or a customer on the web portal's booking page,
/// sends to request an appointment
/// ([`AppointmentScheduler::request`](crate::appointments::AppointmentScheduler::request)).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppointmentRequest {
  pub service_id: i64,
  pub date_occurring: DateTime<Utc>,
  pub customer: CustomerDetails,
}

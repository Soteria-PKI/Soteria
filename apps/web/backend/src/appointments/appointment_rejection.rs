use serde::Deserialize;
use ts_rs::TS;

/// What staff send to reject an appointment
/// ([`AppointmentScheduler::reject`](super::AppointmentScheduler::reject)).
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppointmentRejection {
  /// Why it was rejected, shown to the customer through the desktop app.
  /// `None` when staff don't give a reason.
  #[ts(optional)]
  pub reason: Option<String>,
}

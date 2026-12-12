use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a requested appointment is in the web portal's review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum PortalAppointmentStatus {
  /// Waiting for staff. Every request starts here
  /// ([`WebPortalClient::request_appointment`](super::WebPortalClient::request_appointment)).
  Pending,
  /// Accepted by staff in the web portal.
  Approved,
  /// Refused by staff in the web portal, possibly with a reason.
  Rejected,
  /// Cancelled by the customer from the web portal's public pages.
  Cancelled,
}

use serde::Deserialize;
use ts_rs::TS;

/// What a customer gives on the web portal's tracking page to find their
/// appointment
/// ([`AppointmentScheduler::find_for_customer`](super::AppointmentScheduler::find_for_customer))
/// or cancel it
/// ([`AppointmentScheduler::cancel`](super::AppointmentScheduler::cancel)).
/// Asking for the email too keeps anyone from reading other customers'
/// requests by trying numbers one after the other.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppointmentLookup {
  pub appointment_number: String,
  /// The email the appointment was requested with.
  pub email: String,
}

impl AppointmentLookup {
  /// Returns the lookup trimmed, with the number in uppercase and the email in
  /// lowercase, as they are stored.
  pub fn normalized(&self) -> Self {
    Self {
      appointment_number: self.appointment_number.trim().to_uppercase(),
      email: self.email.trim().to_lowercase(),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn normalizes_like_stored_values() {
    let lookup = AppointmentLookup {
      appointment_number: " rdv-000001 ".to_string(),
      email: " Ada@Example.COM ".to_string(),
    };

    let normalized = lookup.normalized();

    assert_eq!(normalized.appointment_number, "RDV-000001");
    assert_eq!(normalized.email, "ada@example.com");
  }
}

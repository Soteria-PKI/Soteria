use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::ApiError;

/// Who an appointment is for, sent by the desktop app inside an
/// [`AppointmentRequest`](crate::appointments::AppointmentRequest). The email
/// identifies the customer: a later request with the same email updates their
/// name and phone number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CustomerDetails {
  pub name: String,
  pub email: String,
  /// `None` when the customer didn't give one.
  pub phone_number: Option<String>,
}

impl CustomerDetails {
  /// Returns the details trimmed, with the email in lowercase and an empty
  /// phone number removed.
  ///
  /// # Errors
  ///
  /// [`ApiError::Validation`] when the name is empty or the email doesn't
  /// look like one.
  pub fn validated(&self) -> Result<Self, ApiError> {
    let name = self.name.trim();
    if name.is_empty() {
      return Err(ApiError::Validation(
        "The customer's name can't be empty.".to_string(),
      ));
    }

    let email = self.email.trim().to_lowercase();
    let is_email_valid = email
      .split_once('@')
      .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
    if !is_email_valid {
      return Err(ApiError::Validation(format!(
        "\"{email}\" isn't a valid email."
      )));
    }

    let phone_number = self
      .phone_number
      .as_deref()
      .map(str::trim)
      .filter(|phone_number| !phone_number.is_empty())
      .map(str::to_string);

    Ok(Self {
      name: name.to_string(),
      email,
      phone_number,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn details(name: &str, email: &str, phone_number: Option<&str>) -> CustomerDetails {
    CustomerDetails {
      name: name.to_string(),
      email: email.to_string(),
      phone_number: phone_number.map(str::to_string),
    }
  }

  #[test]
  fn normalizes_the_details() {
    let validated = details(" Ada ", " Ada@Example.COM ", Some("  "))
      .validated()
      .unwrap();

    assert_eq!(validated, details("Ada", "ada@example.com", None));
  }

  #[test]
  fn refuses_an_empty_name_or_an_invalid_email() {
    assert!(details(" ", "ada@example.com", None).validated().is_err());
    assert!(details("Ada", "ada.example.com", None).validated().is_err());
    assert!(details("Ada", "@example.com", None).validated().is_err());
  }
}

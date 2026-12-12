use axum::{
  Json,
  http::StatusCode,
  response::{IntoResponse, Response},
};

use super::{ApiErrorBody, ApiErrorCode};
use crate::appointments::ScheduleConflict;

/// The SQLSTATE PostgreSQL gives to a unique-constraint violation.
const UNIQUE_VIOLATION_CODE: &str = "23505";

/// An error returned by a route. It becomes an HTTP response with an
/// [`ApiErrorBody`].
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
  /// A staff route was called without a valid session. Produced by the
  /// [`CurrentStaff`](crate::auth::CurrentStaff) extractor when the session
  /// cookie is missing or expired, or its account was deactivated. (401)
  #[error("You must be logged in.")]
  Unauthenticated,
  /// A desktop route was called without the right `X-Api-Key` header.
  /// Produced by the [`DesktopClient`](crate::auth::DesktopClient) extractor.
  /// (401)
  #[error("The API key is missing or invalid.")]
  InvalidApiKey,
  /// Logging in failed. Produced by
  /// [`StaffDirectory::verify_credentials`](crate::staff::StaffDirectory::verify_credentials)
  /// when the username doesn't exist, the password is wrong, or the account
  /// is deactivated. (401)
  #[error("The username or password is incorrect.")]
  InvalidCredentials,
  /// An internal user called an administrator route. Produced by
  /// [`CurrentStaff::require_administrator`](crate::auth::CurrentStaff::require_administrator).
  /// (403)
  #[error("Only administrators can do this.")]
  Forbidden,
  /// The row named in the request doesn't exist. Produced when looking up an
  /// appointment, a staff account or a service by id or number. (404)
  #[error("This {0} doesn't exist.")]
  NotFound(&'static str),
  /// The request's content is invalid, such as an empty name or a password
  /// that is too short. Produced by the validation in each feature's struct.
  /// (400)
  #[error("{0}")]
  Validation(String),
  /// The appointment can't be booked or decided on at its time. Produced by
  /// [`AppointmentScheduler`](crate::appointments::AppointmentScheduler);
  /// see [`ScheduleConflict`] for each case. (409)
  #[error("{0}")]
  ScheduleConflict(#[from] ScheduleConflict),
  /// The database failed. Produced by any query; the details are logged, not
  /// sent. (500)
  #[error("Something went wrong on the server.")]
  Database(#[from] sqlx::Error),
}

impl ApiError {
  /// Turns a unique-constraint violation into
  /// [`ApiError::Validation`] with `message`, and any other database error
  /// into [`ApiError::Database`].
  pub fn from_unique_violation(error: sqlx::Error, message: &str) -> Self {
    let is_unique_violation = error
      .as_database_error()
      .and_then(|database_error| database_error.code())
      .is_some_and(|code| code == UNIQUE_VIOLATION_CODE);
    if is_unique_violation {
      return Self::Validation(message.to_string());
    }

    Self::Database(error)
  }

  pub fn status_code(&self) -> StatusCode {
    match self {
      Self::Unauthenticated | Self::InvalidApiKey | Self::InvalidCredentials => {
        StatusCode::UNAUTHORIZED
      }
      Self::Forbidden => StatusCode::FORBIDDEN,
      Self::NotFound(_) => StatusCode::NOT_FOUND,
      Self::Validation(_) => StatusCode::BAD_REQUEST,
      Self::ScheduleConflict(_) => StatusCode::CONFLICT,
      Self::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
  }

  pub fn code(&self) -> ApiErrorCode {
    match self {
      Self::Unauthenticated => ApiErrorCode::Unauthenticated,
      Self::InvalidApiKey => ApiErrorCode::InvalidApiKey,
      Self::InvalidCredentials => ApiErrorCode::InvalidCredentials,
      Self::Forbidden => ApiErrorCode::Forbidden,
      Self::NotFound(_) => ApiErrorCode::NotFound,
      Self::Validation(_) => ApiErrorCode::Validation,
      Self::ScheduleConflict(_) => ApiErrorCode::ScheduleConflict,
      Self::Database(_) => ApiErrorCode::Internal,
    }
  }
}

impl IntoResponse for ApiError {
  fn into_response(self) -> Response {
    if let Self::Database(error) = &self {
      tracing::error!(%error, "database error");
    }

    let conflict = match &self {
      Self::ScheduleConflict(conflict) => Some(conflict.clone()),
      _ => None,
    };
    let body = ApiErrorBody {
      code: self.code(),
      message: self.to_string(),
      conflict,
    };

    (self.status_code(), Json(body)).into_response()
  }
}

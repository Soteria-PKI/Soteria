use serde::Serialize;
use ts_rs::TS;

/// What went wrong, sent in [`ApiErrorBody::code`](super::ApiErrorBody::code)
/// so clients can react without reading the message. Each code matches the
/// [`ApiError`](super::ApiError) variant of the same name, which documents
/// when it is produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ApiErrorCode {
  /// See [`ApiError::Unauthenticated`](super::ApiError::Unauthenticated).
  Unauthenticated,
  /// See [`ApiError::InvalidApiKey`](super::ApiError::InvalidApiKey).
  InvalidApiKey,
  /// See [`ApiError::InvalidCredentials`](super::ApiError::InvalidCredentials).
  InvalidCredentials,
  /// See [`ApiError::Forbidden`](super::ApiError::Forbidden).
  Forbidden,
  /// See [`ApiError::NotFound`](super::ApiError::NotFound).
  NotFound,
  /// See [`ApiError::Validation`](super::ApiError::Validation).
  Validation,
  /// See [`ApiError::ScheduleConflict`](super::ApiError::ScheduleConflict).
  ScheduleConflict,
  /// See [`ApiError::Database`](super::ApiError::Database).
  Internal,
}

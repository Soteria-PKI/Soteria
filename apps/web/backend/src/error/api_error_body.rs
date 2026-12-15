use serde::Serialize;
use ts_rs::TS;

use super::ApiErrorCode;
use crate::appointments::ScheduleConflict;

/// The JSON body of every error response, built from an
/// [`ApiError`](super::ApiError).
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ApiErrorBody {
  pub code: ApiErrorCode,
  /// A message that can be shown to the user as is.
  pub message: String,
  /// The conflict in detail, set only when `code` is
  /// [`ApiErrorCode::ScheduleConflict`].
  pub conflict: Option<ScheduleConflict>,
}

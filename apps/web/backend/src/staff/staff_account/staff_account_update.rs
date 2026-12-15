use serde::Deserialize;
use ts_rs::TS;

use crate::staff::StaffRole;

/// What an administrator sends to change a staff account
/// ([`StaffDirectory::update`](crate::staff::StaffDirectory::update)). Fields left
/// out stay as they are.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StaffAccountUpdate {
  #[ts(optional)]
  pub role: Option<StaffRole>,
  #[ts(optional)]
  pub is_active: Option<bool>,
  /// Replaces the password, for someone who forgot theirs.
  #[ts(optional)]
  pub new_password: Option<String>,
}

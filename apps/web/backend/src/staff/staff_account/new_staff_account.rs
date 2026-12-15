use serde::Deserialize;
use ts_rs::TS;

use crate::staff::StaffRole;

/// What an administrator sends to create a staff account
/// ([`StaffDirectory::create`](crate::staff::StaffDirectory::create)).
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewStaffAccount {
  pub username: String,
  pub password: String,
  pub role: StaffRole,
}

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a staff member may do in the web portal. Set when an administrator
/// creates the account ([`StaffDirectory::create`](super::StaffDirectory::create))
/// and changed with [`StaffDirectory::update`](super::StaffDirectory::update).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[sqlx(type_name = "staff_role", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum StaffRole {
  /// Can approve and reject appointments. The default for new accounts.
  Internal,
  /// Can also manage staff accounts and services. The first one is created
  /// with the `create_admin` binary.
  Administrator,
}

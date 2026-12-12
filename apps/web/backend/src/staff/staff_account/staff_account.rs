use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use crate::staff::StaffRole;

/// A staff member's account, without its password hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StaffAccount {
  pub id: i64,
  pub username: String,
  pub role: StaffRole,
  pub is_active: bool,
  pub date_created: DateTime<Utc>,
}

impl StaffAccount {
  pub fn is_administrator(&self) -> bool {
    self.role == StaffRole::Administrator
  }
}

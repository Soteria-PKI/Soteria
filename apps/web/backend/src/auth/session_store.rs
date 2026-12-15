use axum_extra::extract::cookie::{Cookie, SameSite};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::{error::ApiError, staff::StaffAccount};

/// The name of the cookie holding a staff member's session token.
pub const SESSION_COOKIE_NAME: &str = "soteria_session";

/// How long a session lasts before the staff member must log in again.
pub const SESSION_DURATION_HOURS: i32 = 12;

/// Stores staff sessions. The cookie holds a random token; the database only
/// keeps its SHA-256 hash, so a leaked database can't be used to log in.
#[derive(Debug, Clone)]
pub struct SessionStore {
  pool: PgPool,
}

impl SessionStore {
  pub fn new(pool: PgPool) -> Self {
    Self { pool }
  }

  /// Starts a session for the account and returns its token. Expired
  /// sessions are cleaned up at the same time.
  ///
  /// # Errors
  ///
  /// [`ApiError::Database`] when a query fails, such as when no account has
  /// this id.
  pub async fn create(&self, staff_account_id: i64) -> Result<String, ApiError> {
    let token = Self::generate_token();

    sqlx::query("DELETE FROM staff_session WHERE expires_at < now()")
      .execute(&self.pool)
      .await?;
    sqlx::query(
      "INSERT INTO staff_session (token_hash, staff_account_id, expires_at) \
       VALUES ($1, $2, now() + make_interval(hours => $3))",
    )
    .bind(Self::hash_token(&token))
    .bind(staff_account_id)
    .bind(SESSION_DURATION_HOURS)
    .execute(&self.pool)
    .await?;

    Ok(token)
  }

  /// Returns the account logged in with this token, or `None` when the session
  /// doesn't exist or has expired, or its account was deactivated.
  ///
  /// # Errors
  ///
  /// [`ApiError::Database`] when the query fails.
  pub async fn find_staff(&self, token: &str) -> Result<Option<StaffAccount>, ApiError> {
    let account = sqlx::query_as(
      "SELECT a.id, a.username, a.role, a.is_active, a.date_created \
       FROM staff_session s JOIN staff_account a ON a.id = s.staff_account_id \
       WHERE s.token_hash = $1 AND s.expires_at > now() AND a.is_active",
    )
    .bind(Self::hash_token(token))
    .fetch_optional(&self.pool)
    .await?;

    Ok(account)
  }

  /// Ends the session with this token, doing nothing when there is none.
  ///
  /// # Errors
  ///
  /// [`ApiError::Database`] when the query fails.
  pub async fn delete(&self, token: &str) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM staff_session WHERE token_hash = $1")
      .bind(Self::hash_token(token))
      .execute(&self.pool)
      .await?;

    Ok(())
  }

  /// The cookie to send after logging in. It can't be read by scripts
  /// (`HttpOnly`) and isn't sent by other sites (`SameSite=Strict`). It is
  /// dropped when the browser closes; the session itself expires after
  /// [`SESSION_DURATION_HOURS`].
  pub fn cookie(token: String, is_secure: bool) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE_NAME, token))
      .path("/")
      .http_only(true)
      .same_site(SameSite::Strict)
      .secure(is_secure)
      .build()
  }

  /// The cookie to send to remove the session cookie, after logging out.
  pub fn removal_cookie() -> Cookie<'static> {
    Cookie::build(SESSION_COOKIE_NAME).path("/").build()
  }

  fn generate_token() -> String {
    let bytes: [u8; 32] = rand::random();

    Self::to_hex(&bytes)
  }

  fn hash_token(token: &str) -> String {
    Self::to_hex(&Sha256::digest(token.as_bytes()))
  }

  fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{staff::StaffRole, test_support::TestData};

  #[sqlx::test]
  async fn finds_the_staff_of_a_session_until_it_is_deleted(pool: PgPool) {
    let sessions = SessionStore::new(pool.clone());
    let account = TestData::new(pool).staff(StaffRole::Internal).await;
    let token = sessions.create(account.id).await.unwrap();

    let found_account = sessions.find_staff(&token).await.unwrap();
    sessions.delete(&token).await.unwrap();
    let found_after_logout = sessions.find_staff(&token).await.unwrap();

    assert_eq!(found_account, Some(account));
    assert_eq!(found_after_logout, None);
  }
}

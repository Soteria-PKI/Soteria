use password_auth::{generate_hash, verify_password};
use sqlx::PgPool;

use super::{NewStaffAccount, StaffAccount, StaffAccountUpdate, StaffRole};
use crate::error::ApiError;

/// The shortest password a staff account can have.
pub const MIN_PASSWORD_LENGTH: usize = 8;

/// Manages staff accounts: listing, creating and changing them (for
/// administrators), and checking credentials when logging in.
#[derive(Debug, Clone)]
pub struct StaffDirectory {
  pool: PgPool,
}

impl StaffDirectory {
  pub fn new(pool: PgPool) -> Self {
    Self { pool }
  }

  /// Lists every account by username, deactivated ones included.
  ///
  /// # Errors
  ///
  /// [`ApiError::Database`] when the query fails.
  pub async fn list(&self) -> Result<Vec<StaffAccount>, ApiError> {
    let accounts = sqlx::query_as(
      "SELECT id, username, role, is_active, date_created FROM staff_account ORDER BY username",
    )
    .fetch_all(&self.pool)
    .await?;

    Ok(accounts)
  }

  /// Creates an account, storing an Argon2 hash of its password.
  ///
  /// # Errors
  ///
  /// [`ApiError::Validation`] when the username is empty or taken, or the
  /// password is shorter than [`MIN_PASSWORD_LENGTH`].
  pub async fn create(&self, new_account: &NewStaffAccount) -> Result<StaffAccount, ApiError> {
    let username = new_account.username.trim();
    if username.is_empty() {
      return Err(ApiError::Validation(
        "The username can't be empty.".to_string(),
      ));
    }

    Self::check_password(&new_account.password)?;

    let password_hash = generate_hash(&new_account.password);
    sqlx::query_as(
      "INSERT INTO staff_account (username, password_hash, role) VALUES ($1, $2, $3) \
       RETURNING id, username, role, is_active, date_created",
    )
    .bind(username)
    .bind(password_hash)
    .bind(new_account.role)
    .fetch_one(&self.pool)
    .await
    .map_err(|error| ApiError::from_unique_violation(error, "This username is already taken."))
  }

  /// Changes the role, active state or password of an account. A deactivated
  /// account is logged out everywhere.
  ///
  /// # Errors
  ///
  /// - [`ApiError::Validation`] when `acting_account` tries to remove its own
  ///   administrator access (which could leave no administrator), or the new
  ///   password is too short.
  /// - [`ApiError::NotFound`] when no account has this id.
  pub async fn update(
    &self,
    account_id: i64,
    update: &StaffAccountUpdate,
    acting_account: &StaffAccount,
  ) -> Result<StaffAccount, ApiError> {
    let is_own_account = account_id == acting_account.id;
    let is_demotion = update.role == Some(StaffRole::Internal);
    let is_deactivation = update.is_active == Some(false);
    if is_own_account && (is_demotion || is_deactivation) {
      return Err(ApiError::Validation(
        "You can't remove your own administrator access.".to_string(),
      ));
    }

    let password_hash = match &update.new_password {
      Some(password) => {
        Self::check_password(password)?;
        Some(generate_hash(password))
      }
      None => None,
    };

    let mut transaction = self.pool.begin().await?;
    let account: StaffAccount = sqlx::query_as(
      "UPDATE staff_account SET \
         role = COALESCE($2, role), \
         is_active = COALESCE($3, is_active), \
         password_hash = COALESCE($4, password_hash) \
       WHERE id = $1 \
       RETURNING id, username, role, is_active, date_created",
    )
    .bind(account_id)
    .bind(update.role)
    .bind(update.is_active)
    .bind(password_hash)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(ApiError::NotFound("staff account"))?;

    if !account.is_active {
      sqlx::query("DELETE FROM staff_session WHERE staff_account_id = $1")
        .bind(account_id)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;
    Ok(account)
  }

  /// Returns the account matching these credentials.
  ///
  /// # Errors
  ///
  /// [`ApiError::InvalidCredentials`] when the username doesn't exist, the
  /// password is wrong or the account is deactivated, without telling which.
  pub async fn verify_credentials(
    &self,
    username: &str,
    password: &str,
  ) -> Result<StaffAccount, ApiError> {
    let row: Option<(String, i64)> = sqlx::query_as(
      "SELECT password_hash, id FROM staff_account WHERE username = $1 AND is_active",
    )
    .bind(username.trim())
    .fetch_optional(&self.pool)
    .await?;
    let Some((password_hash, account_id)) = row else {
      return Err(ApiError::InvalidCredentials);
    };

    if verify_password(password, &password_hash).is_err() {
      return Err(ApiError::InvalidCredentials);
    }

    let account = sqlx::query_as(
      "SELECT id, username, role, is_active, date_created FROM staff_account WHERE id = $1",
    )
    .bind(account_id)
    .fetch_one(&self.pool)
    .await?;

    Ok(account)
  }

  /// # Errors
  ///
  /// [`ApiError::Validation`] when the password is shorter than
  /// [`MIN_PASSWORD_LENGTH`].
  fn check_password(password: &str) -> Result<(), ApiError> {
    if password.chars().count() < MIN_PASSWORD_LENGTH {
      return Err(ApiError::Validation(format!(
        "The password must have at least {MIN_PASSWORD_LENGTH} characters."
      )));
    }

    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_support::TestData;

  #[sqlx::test]
  async fn verifies_the_password_given_at_creation(pool: PgPool) {
    let directory = StaffDirectory::new(pool.clone());
    let account = TestData::new(pool).staff(StaffRole::Internal).await;

    let verified = directory
      .verify_credentials(&account.username, TestData::PASSWORD)
      .await
      .unwrap();
    let wrong_password = directory
      .verify_credentials(&account.username, "not the password")
      .await;

    assert_eq!(verified, account);
    assert!(matches!(wrong_password, Err(ApiError::InvalidCredentials)));
  }

  #[sqlx::test]
  async fn refuses_short_passwords_and_taken_usernames(pool: PgPool) {
    let directory = StaffDirectory::new(pool.clone());
    let account = TestData::new(pool).staff(StaffRole::Internal).await;
    let short_password = NewStaffAccount {
      username: "someone".to_string(),
      password: "short".to_string(),
      role: StaffRole::Internal,
    };
    let taken_username = NewStaffAccount {
      username: account.username,
      password: TestData::PASSWORD.to_string(),
      role: StaffRole::Internal,
    };

    let short_password_result = directory.create(&short_password).await;
    let taken_username_result = directory.create(&taken_username).await;

    assert!(matches!(
      short_password_result,
      Err(ApiError::Validation(_))
    ));
    assert!(matches!(
      taken_username_result,
      Err(ApiError::Validation(_))
    ));
  }

  #[sqlx::test]
  async fn deactivated_accounts_can_no_longer_log_in(pool: PgPool) {
    let directory = StaffDirectory::new(pool.clone());
    let test_data = TestData::new(pool);
    let administrator = test_data.staff(StaffRole::Administrator).await;
    let account = test_data.staff(StaffRole::Internal).await;
    let deactivation = StaffAccountUpdate {
      is_active: Some(false),
      ..Default::default()
    };

    directory
      .update(account.id, &deactivation, &administrator)
      .await
      .unwrap();
    let login = directory
      .verify_credentials(&account.username, TestData::PASSWORD)
      .await;

    assert!(matches!(login, Err(ApiError::InvalidCredentials)));
  }

  #[sqlx::test]
  async fn administrators_cant_remove_their_own_access(pool: PgPool) {
    let directory = StaffDirectory::new(pool.clone());
    let administrator = TestData::new(pool).staff(StaffRole::Administrator).await;
    let demotion = StaffAccountUpdate {
      role: Some(StaffRole::Internal),
      ..Default::default()
    };

    let result = directory
      .update(administrator.id, &demotion, &administrator)
      .await;

    assert!(matches!(result, Err(ApiError::Validation(_))));
  }
}

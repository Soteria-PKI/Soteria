//! Account creation and login.
//!
//! Neither the username nor the password is stored in plain text:
//!
//! - The username is stored as a SHA-256 hash. It can't be read from the
//!   database, but the same username always gives the same hash, so it can
//!   still be found when logging in.
//! - The password is stored as an Argon2 hash (with a random salt), which is
//!   the recommended way to store passwords. It can only be verified, never
//!   turned back into the original password.

use password_auth::{generate_hash, verify_password};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};
use ts_rs::TS;

/// Safety requirements that a password must meet when an account is created.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PasswordRequirements {
  pub min_length: usize,
  pub require_uppercase: bool,
  pub require_lowercase: bool,
  pub require_digit: bool,
  pub require_special_character: bool,
}

/// The password requirements used by the application. They are used both by
/// the validation below and by the checklist shown on the register page, so
/// they only need to be changed here.
pub const PASSWORD_REQUIREMENTS: PasswordRequirements = PasswordRequirements {
  min_length: 8,
  require_uppercase: true,
  require_lowercase: true,
  require_digit: true,
  require_special_character: true,
};

/// Opens the database created in `lib.rs`, in the app data folder.
fn open_database(app: &AppHandle) -> Result<Connection, String> {
  let database_path = app
    .path()
    .app_data_dir()
    .map_err(|e| e.to_string())?
    .join("soteria-db");

  Connection::open(database_path).map_err(|e| e.to_string())
}

/// Returns the requirements that the password doesn't meet. An empty list
/// means that the password is valid.
fn unmet_password_requirements(password: &str, requirements: &PasswordRequirements) -> Vec<String> {
  let mut unmet = Vec::new();

  if password.chars().count() < requirements.min_length {
    unmet.push(format!("at least {} characters", requirements.min_length));
  }
  if requirements.require_uppercase && !password.chars().any(char::is_uppercase) {
    unmet.push(String::from("an uppercase letter"));
  }
  if requirements.require_lowercase && !password.chars().any(char::is_lowercase) {
    unmet.push(String::from("a lowercase letter"));
  }
  if requirements.require_digit && !password.chars().any(|c| c.is_ascii_digit()) {
    unmet.push(String::from("a number"));
  }
  if requirements.require_special_character && password.chars().all(char::is_alphanumeric) {
    unmet.push(String::from("a special character"));
  }

  unmet
}

/// Hashes a username with SHA-256. The username is trimmed and put in lower
/// case first, so that "Garage" and " garage " are the same account.
fn hash_username(username: &str) -> String {
  let normalized = username.trim().to_lowercase();

  Sha256::digest(normalized.as_bytes())
    .iter()
    .map(|byte| format!("{byte:02x}"))
    .collect()
}

/// Creates a new account. Returns an error message if the username is empty
/// or already taken, or if the password doesn't meet the requirements.
fn insert_account(connection: &Connection, username: &str, password: &str) -> Result<(), String> {
  if username.trim().is_empty() {
    return Err(String::from("The username is required."));
  }

  let unmet = unmet_password_requirements(password, &PASSWORD_REQUIREMENTS);
  if !unmet.is_empty() {
    return Err(format!("The password must contain {}.", unmet.join(", ")));
  }

  let username_hash = hash_username(username);

  let already_exists: bool = connection
    .query_row(
      "SELECT EXISTS(SELECT 1 FROM account WHERE username_hash = ?1)",
      (&username_hash,),
      |row| row.get(0),
    )
    .map_err(|e| e.to_string())?;

  if already_exists {
    return Err(String::from("This username is already taken."));
  }

  connection
    .execute(
      "INSERT INTO account (username_hash, password_hash, date_created) VALUES (?1, ?2, date('now'))",
      (&username_hash, &generate_hash(password)),
    )
    .map_err(|e| e.to_string())?;

  Ok(())
}

/// Returns `true` only if an account with this username exists and the
/// password is the right one.
fn check_login(connection: &Connection, username: &str, password: &str) -> Result<bool, String> {
  let password_hash: Option<String> = connection
    .query_row(
      "SELECT password_hash FROM account WHERE username_hash = ?1",
      (&hash_username(username),),
      |row| row.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())?;

  match password_hash {
    Some(hash) => Ok(verify_password(password, &hash).is_ok()),
    None => Ok(false),
  }
}

/// Returns the password requirements, so that the register page can show them.
#[tauri::command]
pub(crate) fn read_password_requirements() -> PasswordRequirements {
  PASSWORD_REQUIREMENTS
}

/// Creates an account with the given username and password.
///
/// The command is `async` so that hashing the password (which is slow on
/// purpose) doesn't freeze the window.
#[tauri::command]
pub(crate) async fn create_account(
  app: AppHandle,
  username: String,
  password: String,
) -> Result<(), String> {
  let connection = open_database(&app)?;
  insert_account(&connection, &username, &password)
}

/// Returns `true` if the username and the password are valid.
///
/// The command is `async` so that verifying the password (which is slow on
/// purpose) doesn't freeze the window.
#[tauri::command]
pub(crate) async fn login(
  app: AppHandle,
  username: String,
  password: String,
) -> Result<bool, String> {
  let connection = open_database(&app)?;
  check_login(&connection, &username, &password)
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Creates a database in memory with the real schema of the application.
  fn test_connection() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .execute_batch(include_str!("../../../db/soteria-schema.sql"))
      .unwrap();
    connection
  }

  #[test]
  fn valid_password_meets_every_requirement() {
    assert!(unmet_password_requirements("Garage123!", &PASSWORD_REQUIREMENTS).is_empty());
  }

  #[test]
  fn weak_passwords_are_detected() {
    let cases = [
      ("Ga1!", "at least 8 characters"),
      ("garage123!", "an uppercase letter"),
      ("GARAGE123!", "a lowercase letter"),
      ("GarageAbc!", "a number"),
      ("Garage1234", "a special character"),
    ];

    for (password, missing) in cases {
      assert_eq!(
        unmet_password_requirements(password, &PASSWORD_REQUIREMENTS),
        vec![missing]
      );
    }
  }

  #[test]
  fn username_hash_ignores_case_and_spaces() {
    assert_eq!(hash_username("Garage"), hash_username("  garage "));
    assert_ne!(hash_username("garage"), hash_username("garage2"));
    assert_eq!(hash_username("garage").len(), 64);
  }

  #[test]
  fn created_account_can_login() {
    let connection = test_connection();
    insert_account(&connection, "Garage Tremblay", "Garage123!").unwrap();

    assert!(check_login(&connection, "garage tremblay", "Garage123!").unwrap());
  }

  #[test]
  fn wrong_password_or_unknown_username_cannot_login() {
    let connection = test_connection();
    insert_account(&connection, "garage", "Garage123!").unwrap();

    assert!(!check_login(&connection, "garage", "Garage123?").unwrap());
    assert!(!check_login(&connection, "unknown", "Garage123!").unwrap());
  }

  #[test]
  fn username_and_password_are_not_stored_in_plain_text() {
    let connection = test_connection();
    insert_account(&connection, "garage", "Garage123!").unwrap();

    let (username_hash, password_hash): (String, String) = connection
      .query_row(
        "SELECT username_hash, password_hash FROM account",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
      )
      .unwrap();

    assert!(!username_hash.contains("garage"));
    assert!(!password_hash.contains("Garage123!"));
    assert!(password_hash.starts_with("$argon2"));
  }

  #[test]
  fn duplicate_username_is_refused() {
    let connection = test_connection();
    insert_account(&connection, "garage", "Garage123!").unwrap();

    let result = insert_account(&connection, "GARAGE", "Other123!");
    assert_eq!(result, Err(String::from("This username is already taken.")));
  }

  /// SS-277: test data has a demo account for the demo.
  #[test]
  fn demo_account_of_test_data_can_login() {
    let connection = test_connection();
    connection
      .execute_batch(include_str!("../../../db/data_test.sql"))
      .unwrap();

    assert!(check_login(&connection, "demo", "Demo2026!").unwrap());
    assert!(!check_login(&connection, "demo", "Demo2026?").unwrap());
  }

  #[test]
  fn empty_username_or_weak_password_is_refused() {
    let connection = test_connection();

    assert!(insert_account(&connection, "   ", "Garage123!").is_err());
    assert!(insert_account(&connection, "garage", "garage").is_err());
  }
}

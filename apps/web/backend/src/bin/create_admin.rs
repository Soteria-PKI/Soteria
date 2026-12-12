//! Creates an administrator account, so the first person can log in to the
//! web portal and create the other accounts from there.
//!
//! Usage: `cargo run --bin create_admin -- <username>` (or
//! `moon run web-backend:create-admin -- <username>`). The password is asked
//! for without being shown.

use soteria_web_backend::{
  config::BackendConfig,
  staff::{NewStaffAccount, StaffDirectory, StaffRole},
};
use sqlx::PgPool;

/// # Errors
///
/// Fails when the username is missing, the passwords can't be read or don't match, `POSTGRES_URL` isn't
/// set, the database can't be reached or migrated, or [`StaffDirectory::create`] refuses the account.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
  dotenvy::dotenv().ok();

  let username = std::env::args()
    .nth(1)
    .ok_or("usage: create_admin <username>")?;
  let password = rpassword::prompt_password("Password: ")?;
  let password_confirmation = rpassword::prompt_password("Confirm the password: ")?;
  if password != password_confirmation {
    return Err("the passwords don't match".into());
  }

  let pool = PgPool::connect(&BackendConfig::database_url()?).await?;
  sqlx::migrate!().run(&pool).await?;

  let new_account = NewStaffAccount {
    username,
    password,
    role: StaffRole::Administrator,
  };
  let account = StaffDirectory::new(pool).create(&new_account).await?;

  println!("Created the administrator \"{}\".", account.username);
  Ok(())
}

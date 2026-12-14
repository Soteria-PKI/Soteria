//! Shop name and address that printed quotes and invoices show (SS-266). One
//! row (id 1), made by schema.

use super::complete_service::{in_transaction, open, sql};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Settings of shop. Empty text is stored as `None`.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShopSettings {
  pub(crate) shop_name: Option<String>,
  /// Address, can have several lines.
  pub(crate) address: Option<String>,
}

/// Reads shop name and address.
#[tauri::command]
pub(crate) fn read_shop_settings() -> Result<ShopSettings, String> {
  read(&open()?)
}

/// Saves shop name and address. Text is trimmed; empty text clears a value.
#[tauri::command]
pub(crate) fn update_shop_settings(settings: ShopSettings) -> Result<(), String> {
  in_transaction(|connection| update(connection, settings))
}

pub(crate) fn read(connection: &Connection) -> Result<ShopSettings, String> {
  sql(connection.query_row(
    "SELECT shop_name, address FROM shop_settings WHERE id = 1",
    (),
    |row| {
      Ok(ShopSettings {
        shop_name: row.get(0)?,
        address: row.get(1)?,
      })
    },
  ))
}

fn update(connection: &Connection, settings: ShopSettings) -> Result<(), String> {
  let clean = |text: Option<String>| {
    text
      .map(|text| text.trim().to_string())
      .filter(|text| !text.is_empty())
  };
  sql(connection.execute(
    "UPDATE shop_settings SET shop_name = ?1, address = ?2 WHERE id = 1",
    (clean(settings.shop_name), clean(settings.address)),
  ))?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn reads_and_updates_one_row() {
    let connection = Connection::open_in_memory().unwrap();
    crate::backend::db::database_connection::prepare(&connection).unwrap();
    assert_eq!(read(&connection).unwrap(), ShopSettings::default());

    update(
      &connection,
      ShopSettings {
        shop_name: Some("  Soteria Garage ".into()),
        address: Some("12 Main St\nMontreal".into()),
      },
    )
    .unwrap();
    let saved = read(&connection).unwrap();
    assert_eq!(saved.shop_name.as_deref(), Some("Soteria Garage"));
    assert_eq!(saved.address.as_deref(), Some("12 Main St\nMontreal"));

    // Empty text clears a value; schema runs again without a second row.
    update(
      &connection,
      ShopSettings {
        shop_name: Some("Garage".into()),
        address: Some("   ".into()),
      },
    )
    .unwrap();
    crate::backend::db::database_connection::prepare(&connection).unwrap();
    assert_eq!(read(&connection).unwrap().address, None);
    let rows: i64 = connection
      .query_row("SELECT COUNT(*) FROM shop_settings", (), |row| row.get(0))
      .unwrap();
    assert_eq!(rows, 1);
  }
}

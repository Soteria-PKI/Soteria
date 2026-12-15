//! Shop name and address that printed quotes and invoices show (SS-266), and
//! address and key of web portal (plan 011). One row (id 1), made by schema.
//! Shop details and web settings have their own commands, so a save of one
//! never clears other.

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

/// Connection to web portal (Q44, Q51). Empty text is stored as `None`; a
/// missing address or key means web portal is not set up.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WebSettings {
  /// Address of web portal, for example `http://localhost:3000`.
  pub(crate) web_address: Option<String>,
  /// `DESKTOP_API_KEY` of web backend, sent as `X-Api-Key`.
  pub(crate) web_key: Option<String>,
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

/// Reads web portal address and key.
#[tauri::command]
pub(crate) fn read_web_settings() -> Result<WebSettings, String> {
  read_web(&open()?)
}

/// Saves web portal address and key. Text is trimmed; empty text clears a
/// value.
#[tauri::command]
pub(crate) fn update_web_settings(settings: WebSettings) -> Result<(), String> {
  in_transaction(|connection| update_web(connection, settings))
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

pub(crate) fn read_web(connection: &Connection) -> Result<WebSettings, String> {
  sql(connection.query_row(
    "SELECT web_address, web_key FROM shop_settings WHERE id = 1",
    (),
    |row| {
      Ok(WebSettings {
        web_address: row.get(0)?,
        web_key: row.get(1)?,
      })
    },
  ))
}

fn clean(text: Option<String>) -> Option<String> {
  text
    .map(|text| text.trim().to_string())
    .filter(|text| !text.is_empty())
}

fn update(connection: &Connection, settings: ShopSettings) -> Result<(), String> {
  sql(connection.execute(
    "UPDATE shop_settings SET shop_name = ?1, address = ?2 WHERE id = 1",
    (clean(settings.shop_name), clean(settings.address)),
  ))?;
  Ok(())
}

/// Saves address and key. When one of them changes, it may be another web
/// portal: "sent" marks of services, cursor and links to web appointments
/// are cleared, so next sync sends and pulls everything again. Call it in a
/// transaction.
fn update_web(connection: &Connection, settings: WebSettings) -> Result<(), String> {
  let settings = WebSettings {
    web_address: clean(settings.web_address),
    web_key: clean(settings.web_key),
  };
  if read_web(connection)? == settings {
    return Ok(());
  }

  sql(connection.execute(
    "UPDATE shop_settings SET web_address = ?1, web_key = ?2, web_cursor = NULL WHERE id = 1",
    (&settings.web_address, &settings.web_key),
  ))?;
  sql(connection.execute_batch(
    "UPDATE service SET web_sent_version_id = NULL;
     UPDATE appointment SET web_appointment_id = NULL;",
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

  #[test]
  fn shop_details_and_web_settings_do_not_clear_each_other() {
    let connection = Connection::open_in_memory().unwrap();
    crate::backend::db::database_connection::prepare(&connection).unwrap();
    assert_eq!(read_web(&connection).unwrap(), WebSettings::default());

    update_web(
      &connection,
      WebSettings {
        web_address: Some(" http://localhost:3000 ".into()),
        web_key: Some("secret".into()),
      },
    )
    .unwrap();
    update(
      &connection,
      ShopSettings {
        shop_name: Some("Garage".into()),
        address: None,
      },
    )
    .unwrap();
    let web = WebSettings {
      web_address: Some("http://localhost:3000".into()),
      web_key: Some("secret".into()),
    };
    assert_eq!(read_web(&connection).unwrap(), web);

    // Empty key clears it; shop name stays.
    update_web(
      &connection,
      WebSettings {
        web_address: web.web_address.clone(),
        web_key: Some("  ".into()),
      },
    )
    .unwrap();
    assert_eq!(read_web(&connection).unwrap().web_key, None);
    assert_eq!(
      read(&connection).unwrap().shop_name.as_deref(),
      Some("Garage")
    );
  }

  #[test]
  fn changed_address_or_key_clears_sent_marks_cursor_and_web_links() {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/data_test.sql"))
      .unwrap();
    let saved = |address: &str, key: &str| WebSettings {
      web_address: Some(address.into()),
      web_key: Some(key.into()),
    };
    let synced = || {
      connection
        .execute_batch(
          "UPDATE service SET web_sent_version_id = 6 WHERE id = 1;
           UPDATE appointment SET web_appointment_id = 40 WHERE id = 1;
           UPDATE shop_settings SET web_cursor = '2026-12-15T03:10:23Z';",
        )
        .unwrap();
    };
    let links = || -> i64 {
      connection
        .query_row(
          "SELECT (SELECT COUNT(*) FROM service WHERE web_sent_version_id IS NOT NULL)
             + (SELECT COUNT(*) FROM appointment WHERE web_appointment_id IS NOT NULL)
             + (SELECT COUNT(*) FROM shop_settings WHERE web_cursor IS NOT NULL)",
          (),
          |row| row.get(0),
        )
        .unwrap()
    };
    update_web(&connection, saved("http://a", "k")).unwrap();
    synced();

    // Same values, trimmed: nothing changes.
    update_web(&connection, saved(" http://a ", "k ")).unwrap();
    assert_eq!(links(), 3);

    update_web(&connection, saved("http://b", "k")).unwrap();
    assert_eq!(links(), 0);
    assert_eq!(read_web(&connection).unwrap(), saved("http://b", "k"));

    synced();
    update_web(&connection, saved("http://b", "other")).unwrap();
    assert_eq!(links(), 0);
  }
}

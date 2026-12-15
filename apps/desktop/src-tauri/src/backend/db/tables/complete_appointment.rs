//! Approved appointments from web side, for Appointments page. Each read
//! first gives a service order to each approved appointment that has none,
//! with one service line of newest published version of its booked service.

use super::complete_service::{in_transaction, labour_minutes_sql, newest_published_version, sql};
use super::complete_service_order::STATUS_WAITING;
use super::crud_tables::Appointment;
use super::service_order_prices::version_price;
use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

/// One approved appointment with what Appointments page shows about it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppointmentRow {
  appointment: Appointment,
  customer_name: Option<String>,
  customer_email: Option<String>,
  customer_phone: Option<String>,
  /// Name of booked service version.
  service_name: Option<String>,
  version_number: Option<i64>,
  /// Sum of labour duration × quantity of booked version, in minutes.
  duration: i64,
}

/// Approved appointments, sorted by date and time. Makes missing service
/// orders first.
#[tauri::command]
pub(crate) fn read_appointments() -> Result<Vec<AppointmentRow>, String> {
  in_transaction(read_all)
}

fn read_all(connection: &Connection) -> Result<Vec<AppointmentRow>, String> {
  create_service_orders(connection)?;
  read_rows(connection)
}

/// Clears "New" of appointment `id` (SS-279), when its popover opens. An
/// unknown id changes nothing.
///
/// # Errors
///
/// Fails when database cannot be opened or written.
#[tauri::command]
pub(crate) fn mark_appointment_seen(id: i64) -> Result<(), String> {
  in_transaction(|connection| mark_seen(connection, id))
}

/// Clears `is_new` of appointment `id`; see [`mark_appointment_seen`].
///
/// # Errors
///
/// Fails when database cannot be written.
fn mark_seen(connection: &Connection, id: i64) -> Result<(), String> {
  sql(connection.execute(
    "UPDATE appointment SET is_new = 0
     WHERE id = ?1",
    (id,),
  ))?;
  Ok(())
}

/// Makes one service order for each approved appointment with a service and
/// no service order: created today, due on appointment date, customer of
/// appointment, employee of booked version, and one service line (quantity 1)
/// of newest published version of its service, at that version's price. No
/// published version: order has no line. Status "En attente" holds no stock,
/// so no stock moves.
pub(crate) fn create_service_orders(connection: &Connection) -> Result<(), String> {
  let missing: Vec<i64> = sql(
    sql(connection.prepare(
      "SELECT id FROM appointment
       WHERE approved = 1 AND service_order_id IS NULL AND service_id IS NOT NULL",
    ))?
    .query_map((), |row| row.get(0))
    .and_then(Iterator::collect),
  )?;

  for appointment_id in missing {
    // No row when booked service no longer exists: skip, so no old id links.
    let inserted = sql(connection.execute(
      "INSERT INTO service_order (date_created, date_due, employee_id, customer_id, notes_receipt, status_id)
       SELECT date('now', 'localtime'), appointment.date_occurring, service.employee_id,
         appointment.customer_id,
         'Appointment ' || printf('RDV-%06d', COALESCE(appointment.appointment_number, appointment.id)) || ' · '
           || service.name || COALESCE(' (v' || service.version_number || ')', ''),
         ?2
       FROM appointment JOIN service ON service.id = appointment.service_id
       WHERE appointment.id = ?1",
      (appointment_id, STATUS_WAITING),
    ))?;
    if inserted == 0 {
      continue;
    }
    let order_id = connection.last_insert_rowid();

    let service_id: i64 = sql(connection.query_row(
      "SELECT service_id FROM appointment WHERE id = ?1",
      (appointment_id,),
      |row| row.get(0),
    ))?;
    // Booked id can be a version or a working copy.
    if let Some(version_id) = sql(newest_published_version(connection, service_id))? {
      let price = sql(version_price(connection, version_id))?;
      sql(connection.execute(
        "INSERT INTO junc_service_order_service
           (service_order_id, service_id, quantity, unit_price, unit_cost)
         VALUES (?1, ?2, 1, ?3, ?4)",
        (order_id, version_id, price.unit_price, price.unit_cost),
      ))?;
      // Note names version on line, which can be newer than booked one.
      sql(connection.execute(
        "UPDATE service_order SET notes_receipt =
           'Appointment '
             || (SELECT printf('RDV-%06d', COALESCE(appointment_number, id)) FROM appointment WHERE id = ?2)
           || ' · ' || service.name || ' (v' || service.version_number || ')'
         FROM service WHERE service.id = ?3 AND service_order.id = ?1",
        (order_id, appointment_id, version_id),
      ))?;
    }
    sql(connection.execute(
      "UPDATE appointment SET service_order_id = ?1 WHERE id = ?2",
      (order_id, appointment_id),
    ))?;
  }
  Ok(())
}

fn read_rows(connection: &Connection) -> Result<Vec<AppointmentRow>, String> {
  // `appointment.*` comes first: `Appointment::from_row` reads by position.
  let mut statement = sql(connection.prepare(&format!(
    "SELECT appointment.*,
       customer.name AS customer_name, customer.email AS customer_email,
       customer.phone_number AS customer_phone,
       service.name AS service_name, service.version_number AS version_number,
       {} AS duration
     FROM appointment
     LEFT JOIN customer ON customer.id = appointment.customer_id
     LEFT JOIN service ON service.id = appointment.service_id
     WHERE appointment.approved = 1
     ORDER BY appointment.date_occurring, appointment.time_occurring",
    labour_minutes_sql("appointment.service_id")
  )))?;
  sql(
    statement
      .query_map((), |row| {
        Ok(AppointmentRow {
          appointment: Appointment::from_row(row)?,
          customer_name: row.get("customer_name")?,
          customer_email: row.get("customer_email")?,
          customer_phone: row.get("customer_phone")?,
          service_name: row.get("service_name")?,
          version_number: row.get("version_number")?,
          duration: row.get("duration")?,
        })
      })
      .and_then(Iterator::collect),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Real schema and test data: 27 appointments, 25 approved (4 and 13 are
  /// not). Approved 1 to 3, 5, 16, 20 and 21 already have a service order
  /// (order of 16 is archived); 18 has no service.
  fn seeded() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .pragma_update(None, "foreign_keys", true)
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/data_test.sql"))
      .unwrap();
    connection
  }

  fn count(connection: &Connection, sql: &str) -> i64 {
    connection.query_row(sql, (), |row| row.get(0)).unwrap()
  }

  #[test]
  fn makes_one_service_order_per_approved_appointment() {
    let connection = seeded();
    let orders_before = count(&connection, "SELECT COUNT(*) FROM service_order");

    let rows = read_all(&connection).unwrap();
    read_all(&connection).unwrap();

    assert_eq!(rows.len(), 25);
    assert!(
      rows
        .iter()
        .filter(|row| row.appointment.id != 18)
        .all(|row| row.appointment.service_order_id.is_some())
    );
    // 25 approved, 7 linked already, 1 without service: 17 new orders over 2
    // reads. Archived order of 16 is not replaced.
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM service_order") - orders_before,
      17
    );
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM appointment WHERE id IN (4, 13) AND service_order_id IS NULL"
      ),
      2
    );
    assert_eq!(
      count(
        &connection,
        "SELECT service_order_id FROM appointment WHERE id = 1"
      ),
      1
    );
    // Sorted by date, then time.
    assert_eq!(rows[0].appointment.id, 1);
    assert!(rows[0].customer_name.is_some());
    assert_eq!(rows[0].version_number, Some(1));
  }

  /// Service id and frozen values of only service line of `order`.
  fn service_line(connection: &Connection, order: i64) -> (i64, i64, f64, f64, bool, bool) {
    connection
      .query_row(
        "SELECT service_id, quantity, unit_price, unit_cost, price_changed, price_estimated
         FROM junc_service_order_service WHERE service_order_id = ?1",
        (order,),
        |r| {
          Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
          ))
        },
      )
      .unwrap()
  }

  fn order_of(connection: &Connection, appointment: i64) -> Option<i64> {
    connection
      .query_row(
        "SELECT service_order_id FROM appointment WHERE id = ?1",
        (appointment,),
        |row| row.get(0),
      )
      .unwrap()
  }

  #[test]
  fn service_order_gets_one_service_line_and_fields() {
    let connection = seeded();
    // Version 6 books 2 × labour 1.
    connection
      .execute(
        "UPDATE junc_service_labour SET quantity = 2 WHERE service_id = 6",
        (),
      )
      .unwrap();
    let stock_before = count(&connection, "SELECT SUM(quantity) FROM item")
      + count(
        &connection,
        "SELECT SUM(COALESCE(quantity, 0)) FROM assembly",
      );

    let rows = read_all(&connection).unwrap();
    // Appointment 1006 books version 6 and has no service order yet.
    let row = rows.iter().find(|row| row.appointment.id == 6).unwrap();
    let order = row.appointment.service_order_id.unwrap();

    let (due, status, notes, employee): (String, i64, String, Option<i64>) = connection
      .query_row(
        "SELECT date_due, status_id, notes_receipt, employee_id FROM service_order WHERE id = ?1",
        (order,),
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
      )
      .unwrap();
    assert_eq!(due, "2026-12-14");
    assert_eq!(status, STATUS_WAITING);
    assert_eq!(notes, "Appointment RDV-001006 · Brake Pad Replacement (v1)");
    assert_eq!(employee, Some(2));

    // One service line of version 6 at its final price; no part lines.
    let expected = version_price(&connection, 6).unwrap();
    assert_eq!(
      service_line(&connection, order),
      (6, 1, 484.98, expected.unit_cost, false, false)
    );
    assert!(expected.unit_cost > 0.0);
    for kind in ["item", "labour", "assembly"] {
      assert_eq!(
        count(
          &connection,
          &format!(
            "SELECT COUNT(*) FROM junc_service_order_{kind} WHERE service_order_id = {order}"
          ),
        ),
        0
      );
    }
    // En attente holds no stock.
    assert_eq!(
      count(&connection, "SELECT SUM(quantity) FROM item")
        + count(
          &connection,
          "SELECT SUM(COALESCE(quantity, 0)) FROM assembly"
        ),
      stock_before
    );
    assert_eq!(
      row.duration,
      2 * count(&connection, "SELECT duration FROM labour WHERE id = 1")
    );
  }

  #[test]
  fn service_line_points_to_newest_published_version() {
    let connection = seeded();
    // 6 books old version 15 of service 14; 7 books working copy 14.
    connection
      .execute_batch(
        "UPDATE appointment SET service_id = 15 WHERE id = 6;
         UPDATE appointment SET service_id = 14 WHERE id = 7;",
      )
      .unwrap();

    read_all(&connection).unwrap();

    let expected = version_price(&connection, 16).unwrap();
    for appointment in [6, 7] {
      let order = order_of(&connection, appointment).unwrap();
      assert_eq!(
        service_line(&connection, order),
        (16, 1, 165.0, expected.unit_cost, false, false)
      );
      let (note, version): (String, i64) = connection
        .query_row(
          "SELECT notes_receipt, version_number FROM service_order, service
           WHERE service_order.id = ?1 AND service.id = 16",
          (order,),
          |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
      assert!(note.ends_with(&format!(" (v{version})")), "{note}");
    }
  }

  #[test]
  fn no_published_version_gives_order_without_service_line() {
    let connection = seeded();
    // 11 is a draft with no version; 13 is a version of archived service 12.
    connection
      .execute_batch(
        "UPDATE appointment SET service_id = 11 WHERE id = 6;
         UPDATE appointment SET service_id = 13 WHERE id = 7;",
      )
      .unwrap();

    read_all(&connection).unwrap();

    for appointment in [6, 7] {
      // Order is still made, and still waits.
      let order = order_of(&connection, appointment).unwrap();
      assert_eq!(
        count(
          &connection,
          &format!("SELECT status_id FROM service_order WHERE id = {order}"),
        ),
        STATUS_WAITING
      );
      assert_eq!(
        count(
          &connection,
          &format!(
            "SELECT COUNT(*) FROM junc_service_order_service WHERE service_order_id = {order}"
          ),
        ),
        0
      );
    }
  }

  #[test]
  fn skips_appointment_whose_service_no_longer_exists() {
    let connection = seeded();
    // Web side can send a service id that desktop does not have.
    connection
      .execute_batch(
        "PRAGMA foreign_keys = OFF;
         INSERT INTO appointment (id, appointment_number, date_taken, date_occurring, approved,
           service_id, customer_id, time_occurring)
           VALUES (99, 1099, '2026-12-11', '2026-12-19', 1, 999, 1, '12:00');
         PRAGMA foreign_keys = ON;",
      )
      .unwrap();

    let rows = read_all(&connection).unwrap();

    let missing = rows.iter().find(|row| row.appointment.id == 99).unwrap();
    assert_eq!(missing.appointment.service_order_id, None);
    // Other appointments still get their own order, each a different one
    // (24: 99 and 18 have none).
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(DISTINCT service_order_id) FROM appointment WHERE approved = 1"
      ),
      24
    );
  }

  #[test]
  fn test_data_is_never_new() {
    let connection = seeded();

    let rows = read_all(&connection).unwrap();

    assert!(rows.iter().all(|row| !row.appointment.is_new));
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM appointment WHERE is_new = 1"
      ),
      0
    );
  }

  #[test]
  fn mark_seen_clears_only_its_appointment() {
    let connection = seeded();

    connection
      .execute("UPDATE appointment SET is_new = 1 WHERE id IN (6, 7)", ())
      .unwrap();

    mark_seen(&connection, 6).unwrap();
    mark_seen(&connection, 999).unwrap();

    let rows = read_all(&connection).unwrap();

    let is_new = |id: i64| {
      rows
        .iter()
        .find(|row| row.appointment.id == id)
        .unwrap()
        .appointment
        .is_new
    };
    assert!(!is_new(6));
    assert!(is_new(7));
  }

  /// Test data has at least one service order in each state of SS-248 (seed
  /// data).
  #[test]
  fn test_data_covers_each_service_order_state() {
    let connection = seeded();
    read_all(&connection).unwrap();
    let status = |id: i64| {
      count(
        &connection,
        &format!("SELECT status_id FROM service_order WHERE id = {id}"),
      )
    };

    // En attente, En cours, Fini, Archivé.
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(DISTINCT status_id) FROM service_order"
      ),
      4
    );
    // 9 (from 1016) and 11 (made by hand) archived; 10 waits.
    assert_eq!(status(9), 4);
    assert_eq!(status(11), 4);
    assert_eq!(status(10), 1);
    // "En cours" order 8 holds 2 × item 1.
    assert_eq!(
      count(
        &connection,
        "SELECT quantity FROM junc_service_order_item
         JOIN service_order ON service_order.id = service_order_id
         WHERE service_order_id = 8 AND item_id = 1 AND status_id = 2"
      ),
      2
    );
    // 1016 keeps its archived order 9; 1018 (no service) gets none.
    assert_eq!(
      count(
        &connection,
        "SELECT service_order_id FROM appointment WHERE id = 16"
      ),
      9
    );
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM appointment WHERE id = 18 AND service_order_id IS NULL"
      ),
      1
    );
    // Order 10 stays after its appointment (1017) was deleted.
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM service_order
         WHERE id = 10 AND id NOT IN (SELECT service_order_id FROM appointment
           WHERE service_order_id IS NOT NULL)"
      ),
      1
    );
  }
}

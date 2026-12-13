//! Approved appointments from web side, for Appointments page. Each read
//! first gives a service order to each approved appointment that has none,
//! made from its booked service version.

use super::complete_service::{in_transaction, sql};
use super::complete_service_order::STATUS_WAITING;
use super::crud_tables::Appointment;
use crate::backend::db::service_migration::LINE_KINDS;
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

/// Makes one service order for each approved appointment with a service and
/// no service order: created today, due on appointment date, customer of
/// appointment, employee and lines (with quantities) of booked version.
/// Status "En attente" holds no stock, so no stock moves.
fn create_service_orders(connection: &Connection) -> Result<(), String> {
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
         'Appointment ' || COALESCE(appointment.appointment_number, appointment.id) || ' · '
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

    for kind in LINE_KINDS {
      sql(connection.execute(
        &format!(
          "INSERT INTO junc_service_order_{kind} (service_order_id, {kind}_id, quantity)
           SELECT ?1, {kind}_id, quantity FROM junc_service_{kind}
           WHERE service_id = (SELECT service_id FROM appointment WHERE id = ?2)"
        ),
        (order_id, appointment_id),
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
  let mut statement = sql(connection.prepare(
    "SELECT appointment.*,
       customer.name AS customer_name, customer.email AS customer_email,
       customer.phone_number AS customer_phone,
       service.name AS service_name, service.version_number AS version_number,
       (SELECT COALESCE(SUM(COALESCE(labour.duration, 0) * line.quantity), 0)
        FROM junc_service_labour AS line JOIN labour ON labour.id = line.labour_id
        WHERE line.service_id = appointment.service_id) AS duration
     FROM appointment
     LEFT JOIN customer ON customer.id = appointment.customer_id
     LEFT JOIN service ON service.id = appointment.service_id
     WHERE appointment.approved = 1
     ORDER BY appointment.date_occurring, appointment.time_occurring",
  ))?;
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

  /// Real schema and test data: 15 appointments, 13 approved (4 and 13 are
  /// not). Approved 1 to 3 and 5 already have a service order.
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

    assert_eq!(rows.len(), 13);
    assert!(
      rows
        .iter()
        .all(|row| row.appointment.service_order_id.is_some())
    );
    // 13 approved, 4 linked already: 9 new orders over 2 reads.
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM service_order") - orders_before,
      9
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

  #[test]
  fn service_order_copies_version_lines_and_fields() {
    let connection = seeded();
    // Version 6 books 2 × labour 1.
    connection
      .execute(
        "UPDATE junc_service_labour SET quantity = 2 WHERE service_id = 6",
        (),
      )
      .unwrap();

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
    assert_eq!(notes, "Appointment 1006 · Brake Pad Replacement (v1)");
    assert_eq!(employee, Some(2));

    let quantity = |kind: &str| -> i64 {
      count(
        &connection,
        &format!(
          "SELECT SUM(quantity) FROM junc_service_order_{kind} WHERE service_order_id = {order}"
        ),
      )
    };
    assert_eq!(quantity("labour"), 2);
    assert_eq!(quantity("item"), 1);
    assert_eq!(quantity("assembly"), 1);
    assert_eq!(
      row.duration,
      2 * count(&connection, "SELECT duration FROM labour WHERE id = 1")
    );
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
           VALUES (16, 1016, '2026-12-11', '2026-12-19', 1, 999, 1, '12:00');
         PRAGMA foreign_keys = ON;",
      )
      .unwrap();

    let rows = read_all(&connection).unwrap();

    let missing = rows.iter().find(|row| row.appointment.id == 16).unwrap();
    assert_eq!(missing.appointment.service_order_id, None);
    // Other appointments still get their own order, each a different one.
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(DISTINCT service_order_id) FROM appointment WHERE approved = 1"
      ),
      13
    );
  }
}

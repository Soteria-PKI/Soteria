use sqlx::PgPool;

mod cancellations;
mod decisions;
mod desktop_feed;
mod queries;
mod requests;

/// Takes appointment requests from the desktop app and from customers on the
/// web portal, lets staff decide on them, and lets customers cancel them. Its
/// methods are split by purpose:
///
/// - `requests.rs`: [`AppointmentScheduler::request`].
/// - `cancellations.rs`: [`AppointmentScheduler::cancel`].
/// - `decisions.rs`: [`AppointmentScheduler::approve`],
///   [`AppointmentScheduler::reject`] and
///   [`AppointmentScheduler::check_availability`].
/// - `desktop_feed.rs`: [`AppointmentScheduler::changed_since`].
/// - `queries.rs`: [`AppointmentScheduler::list`],
///   [`AppointmentScheduler::find`],
///   [`AppointmentScheduler::find_by_number`],
///   [`AppointmentScheduler::find_for_customer`] and
///   [`AppointmentScheduler::busy_slots`].
#[derive(Debug, Clone)]
pub struct AppointmentScheduler {
  pool: PgPool,
}

impl AppointmentScheduler {
  pub fn new(pool: PgPool) -> Self {
    Self { pool }
  }
}

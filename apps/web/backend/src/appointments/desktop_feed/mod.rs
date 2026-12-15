//! The appointments the desktop app copies: those decided on or cancelled
//! since its last sync
//! ([`AppointmentScheduler::changed_since`](crate::appointments::AppointmentScheduler::changed_since)).

mod desktop_appointment;
mod desktop_appointment_feed;
mod desktop_appointment_feed_query;

pub use desktop_appointment::*;
pub use desktop_appointment_feed::*;
pub use desktop_appointment_feed_query::*;

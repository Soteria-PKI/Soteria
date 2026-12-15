//! Appointments: requested from the desktop app or by customers on the web
//! portal's public pages, then approved or rejected by staff through
//! [`AppointmentScheduler`]. Customers can also cancel their own.

mod appointment;
mod appointment_list_query;
mod appointment_lookup;
mod appointment_rejection;
mod appointment_request;
mod appointment_status;
mod busy_slot;
mod desktop_feed;
mod scheduling;
mod time_slot;

pub use appointment::*;
pub use appointment_list_query::*;
pub use appointment_lookup::*;
pub use appointment_rejection::*;
pub use appointment_request::*;
pub use appointment_status::*;
pub use busy_slot::*;
pub use desktop_feed::*;
pub use scheduling::*;
pub use time_slot::*;

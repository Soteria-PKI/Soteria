//! Booking appointments and deciding on them ([`AppointmentScheduler`]), and
//! why that can be refused ([`ScheduleConflict`]).

mod appointment_scheduler;
mod schedule_conflict;

pub use appointment_scheduler::*;
pub use schedule_conflict::*;

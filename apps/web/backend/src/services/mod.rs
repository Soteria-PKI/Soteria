//! The services customers can book an appointment for.

mod desktop_service;
mod service;
mod service_availability;
mod service_catalogue;

pub use desktop_service::*;
pub use service::*;
pub use service_availability::*;
pub use service_catalogue::*;

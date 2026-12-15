//! The services customers can book an appointment for.

mod desktop_service;
mod new_service;
mod service;
mod service_catalogue;
mod service_update;

pub use desktop_service::*;
pub use new_service::*;
pub use service::*;
pub use service_catalogue::*;
pub use service_update::*;

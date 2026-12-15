//! The API's routes, one struct per area, merged by [`ApiRouter`].

mod api_router;
mod appointment_routes;
mod auth_routes;
mod desktop_routes;
mod public_routes;
mod service_routes;
mod staff_routes;

pub use api_router::*;
pub use appointment_routes::*;
pub use auth_routes::*;
pub use desktop_routes::*;
pub use public_routes::*;
pub use service_routes::*;
pub use staff_routes::*;

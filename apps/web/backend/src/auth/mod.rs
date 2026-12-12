//! Who is calling the API: a logged-in staff member ([`CurrentStaff`], with a
//! session from [`SessionStore`]) or the desktop app ([`DesktopClient`]).

mod current_staff;
mod desktop_client;
mod login_credentials;
mod session_store;

pub use current_staff::*;
pub use desktop_client::*;
pub use login_credentials::*;
pub use session_store::*;

use axum::Router;
use tower_http::trace::TraceLayer;

use super::{
  AppointmentRoutes, AuthRoutes, DesktopRoutes, PublicRoutes, ServiceRoutes, StaffRoutes,
};
use crate::app_state::AppState;

/// Builds the router serving the whole API under `/api`.
pub struct ApiRouter;

impl ApiRouter {
  pub fn build(state: AppState) -> Router {
    let api = Router::new()
      .nest("/auth", AuthRoutes::router())
      .nest("/appointments", AppointmentRoutes::router())
      .nest("/staff", StaffRoutes::router())
      .nest("/services", ServiceRoutes::router())
      .nest("/desktop", DesktopRoutes::router())
      .nest("/public", PublicRoutes::router());

    Router::new()
      .nest("/api", api)
      .layer(TraceLayer::new_for_http())
      .with_state(state)
  }
}

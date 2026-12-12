use reqwest::{Client, Response};
use serde::{Deserialize, de::DeserializeOwned};

use super::{PortalAppointmentRequest, PortalAppointmentResult, PortalService};

/// The web portal's address when `WEB_PORTAL_URL` isn't set at build time: the local backend.
pub const DEFAULT_WEB_PORTAL_URL: &str = "http://localhost:3000";

/// The header in which the API key is sent, checked by the web backend.
const API_KEY_HEADER: &str = "X-Api-Key";

/// The part of the web portal's error responses shown to the user.
#[derive(Deserialize)]
struct PortalErrorBody {
  message: String,
}

/// Calls the web portal's `/api/desktop` routes, authenticated with its API key.
///
/// The address and the key are set when building the app, through the `WEB_PORTAL_URL` and
/// `DESKTOP_API_KEY` environment variables (see [`WebPortalClient::from_build_env`]).
#[derive(Debug, Clone)]
pub struct WebPortalClient {
  http: Client,
  base_url: String,
  /// `None` when the app was built without `DESKTOP_API_KEY`: every call then fails.
  api_key: Option<String>,
}

impl WebPortalClient {
  pub fn new(base_url: &str, api_key: Option<String>) -> Self {
    Self {
      http: Client::new(),
      base_url: base_url.trim_end_matches('/').to_string(),
      api_key,
    }
  }

  /// Uses the `WEB_PORTAL_URL` (or [`DEFAULT_WEB_PORTAL_URL`]) and `DESKTOP_API_KEY` given when
  /// the app was built.
  pub fn from_build_env() -> Self {
    let base_url = option_env!("WEB_PORTAL_URL").unwrap_or(DEFAULT_WEB_PORTAL_URL);
    let api_key = option_env!("DESKTOP_API_KEY").map(str::to_string);

    Self::new(base_url, api_key)
  }

  /// The services that can be requested.
  ///
  /// # Errors
  ///
  /// Fails when the app was built without the right `DESKTOP_API_KEY`, the web portal can't be
  /// reached, or its answer can't be read.
  pub async fn list_services(&self) -> Result<Vec<PortalService>, String> {
    let request = self.http.get(self.url("/services"));

    self.send(request).await
  }

  /// Sends a request for an appointment; it stays pending until staff decide on it.
  ///
  /// # Errors
  ///
  /// Fails when the app was built without the right `DESKTOP_API_KEY`, the web portal can't be
  /// reached, or its answer can't be read.
  ///
  /// The web portal refuses invalid customer details, a date in the past, a service that can't be
  /// booked and a time that is already taken.
  pub async fn request_appointment(
    &self,
    request: &PortalAppointmentRequest,
  ) -> Result<PortalAppointmentResult, String> {
    let http_request = self.http.post(self.url("/appointments")).json(request);

    self.send(http_request).await
  }

  /// Where a request is at, from the number given when it was sent.
  ///
  /// # Errors
  ///
  /// Fails when the app was built without the right `DESKTOP_API_KEY`, the web portal can't be
  /// reached, or its answer can't be read.
  ///
  /// The web portal refuses a number that doesn't exist.
  pub async fn appointment_status(
    &self,
    appointment_number: &str,
  ) -> Result<PortalAppointmentResult, String> {
    let path = format!("/appointments/{appointment_number}");
    let request = self.http.get(self.url(&path));

    self.send(request).await
  }

  fn url(&self, path: &str) -> String {
    format!("{}/api/desktop{path}", self.base_url)
  }

  /// Sends a request with the API key and reads the answer as `T`.
  ///
  /// # Errors
  ///
  /// Returns a message that can be shown to the user when:
  ///
  /// - the app was built without `DESKTOP_API_KEY`;
  /// - the web portal can't be reached;
  /// - the web portal refuses the request (see [`WebPortalClient::error_message`]);
  /// - the answer can't be read as `T`.
  async fn send<T: DeserializeOwned>(&self, request: reqwest::RequestBuilder) -> Result<T, String> {
    let Some(api_key) = &self.api_key else {
      return Err(String::from(
        "The web portal isn't set up: build the app with DESKTOP_API_KEY.",
      ));
    };

    let response = request
      .header(API_KEY_HEADER, api_key)
      .send()
      .await
      .map_err(|_| String::from("The web portal can't be reached."))?;
    if !response.status().is_success() {
      return Err(Self::error_message(response).await);
    }

    response
      .json()
      .await
      .map_err(|e| format!("The web portal's answer can't be read: {e}"))
  }

  /// The message of an error response, or its status when it has none.
  async fn error_message(response: Response) -> String {
    let status = response.status();

    match response.json::<PortalErrorBody>().await {
      Ok(body) => body.message,
      Err(_) => format!("The web portal answered with {status}."),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn builds_urls_under_the_desktop_routes() {
    let client = WebPortalClient::new("https://portal.example.com/", None);

    assert_eq!(
      client.url("/services"),
      "https://portal.example.com/api/desktop/services"
    );
  }

  #[test]
  fn fails_without_an_api_key() {
    let client = WebPortalClient::new(DEFAULT_WEB_PORTAL_URL, None);

    let result = tauri::async_runtime::block_on(client.list_services());

    assert!(result.unwrap_err().contains("DESKTOP_API_KEY"));
  }
}
